use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use std::io::Read;

use gpui::{
    App, AppContext, ClipboardItem, Context, Entity, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Window, div, px,
};
use gpui_kit::base::StyledExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, Selectable, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    notification::Notification,
    scroll::ScrollableElement,
};
use gpui_kit::prelude::FluentBuilder;
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::api;
use crate::models::{FileReport, ReportAttributes, ScanEntry, Verdict, relative_date};
use crate::storage::Storage;
use crate::theme::palette;
use crate::ui::{field, label};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    File,
    Options,
    About,
}

#[derive(Clone)]
struct SelectedFile {
    path: PathBuf,
    name: String,
    md5: String,
    sha1: String,
    sha256: String,
}

struct ReportView {
    attrs: ReportAttributes,
    raw: String,
}

pub struct AppView {
    menu: Option<Menu>,
    storage: Storage,
    api_key: String,
    api_input: Entity<InputState>,
    selected: Option<SelectedFile>,
    report: Option<ReportView>,
    busy: bool,
    status: Option<String>,
    error: Option<String>,
    data_dir: String,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let storage = Storage::new().expect("Could not create the application data directory");
        let api_key = storage.api_key();
        let key_for_input = api_key.clone();
        let data_dir = storage.app_dir().to_string_lossy().into_owned();

        let api_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder("API key")
                .masked(true);
            state.set_value(key_for_input, window, cx);
            state
        });

        Self {
            menu: None,
            storage,
            api_key,
            api_input,
            selected: None,
            report: None,
            busy: false,
            status: None,
            error: None,
            data_dir,
        }
    }

    fn has_key(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    // ---------------------------------------------------------------- actions

    fn pick_file(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open file".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                if let Some(path) = paths.into_iter().next() {
                    this.update(cx, |this, cx| this.prepare_file(path, cx)).ok();
                }
            }
        })
        .detach();
    }

    fn prepare_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.menu = None;
        let hash_path = path.clone();
        let task = cx.background_executor().spawn(async move {
            let mut input = std::fs::File::open(&hash_path).context("Cannot open file")?;
            let mut md5 = md5::Md5::new();
            let mut sha1 = Sha1::new();
            let mut sha256 = Sha256::new();
            let mut bytes = Vec::new();
            input.read_to_end(&mut bytes)?;
            md5.update(&bytes);
            sha1.update(&bytes);
            sha256.update(&bytes);
            Ok::<_, anyhow::Error>((
                format!("{:x}", md5.finalize()),
                format!("{:x}", sha1.finalize()),
                format!("{:x}", sha256.finalize()),
            ))
        });

        cx.spawn(async move |this, cx| {
            match task.await {
                Ok((md5, sha1, sha256)) => {
                    this.update(cx, |this, cx| {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.to_string_lossy().into_owned());
                        this.selected = Some(SelectedFile {
                            path: path.clone(),
                            name,
                            md5,
                            sha1,
                            sha256,
                        });
                        this.report = None;
                        this.error = None;
                        cx.notify();
                    })
                    .ok();
                }
                Err(err) => {
                    this.update(cx, |this, cx| {
                        this.error = Some(format!("Cannot read file: {err:#}"));
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if !self.has_key() {
            message_box(
                window,
                cx,
                "msg-key",
                "API key",
                "You haven't set you API key yet! Use Options -> Api Key.",
            );
            return;
        }
        let Some(file) = self.selected.clone() else {
            message_box(window, cx, "msg-file", "Notice", "You haven't selected file yet!");
            return;
        };

        self.busy = true;
        self.report = None;
        self.status = Some("Uploading file...".to_owned());
        cx.notify();

        let key = self.api_key.clone();
        let path = file.path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { api::scan_file(&key, &path) });

        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let hash = file.sha256.clone();
            match result {
                Ok(_) => {
                    this.update(cx, |this, cx| {
                        this.history_entry(&file);
                        cx.notify();
                    })
                    .ok();
                    this.update_in(cx, |this, window, cx| {
                        window.push_notification(
                            Notification::success("Successful upload!").title("Request Status"),
                            cx,
                        );
                        this.poll_report(hash, 20, window, cx);
                    })
                    .ok();
                }
                Err(err) => {
                    this.update_in(cx, |_, window, cx| {
                        message_box(
                            window,
                            cx,
                            "msg-upload-err",
                            "Request Status",
                            format!("Failed upload!\n\n{err:#}"),
                        );
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn history_entry(&mut self, file: &SelectedFile) {
        let entry = ScanEntry::from_parts(
            file.name.clone(),
            file.path.to_string_lossy().into_owned(),
            std::fs::metadata(&file.path).map(|m| m.len()).unwrap_or(0),
            file.sha256.clone(),
        );
        let mut history = self.storage.history();
        if !history.iter().any(|e| e.hash == entry.hash) {
            history.insert(0, entry);
            let _ = self.storage.save_history(&history);
        }
    }

    fn poll_report(
        &mut self,
        hash: String,
        attempts: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.status = Some("Requesting report...".to_owned());
        cx.notify();

        let key = self.api_key.clone();
        cx.spawn_in(window, async move |this, cx| {
            let mut found: Option<FileReport> = None;
            let mut last_error = String::new();

            for attempt in 0..attempts {
                let k = key.clone();
                let h = hash.clone();
                let task = cx
                    .background_executor()
                    .spawn(async move { api::get_report(&k, &h) });
                match task.await {
                    Ok(report) => {
                        let ready = report.data.as_ref().map(|d| stats_total(&d.attributes.last_analysis_stats) > 0).unwrap_or(false);
                        if ready {
                            found = Some(report);
                            break;
                        }
                        last_error = "Analysis is still queued".to_owned();
                    }
                    Err(err) => last_error = format!("{err:#}"),
                }
                if attempt + 1 < attempts {
                    this.update(cx, |this, cx| {
                        this.status = Some(format!("Waiting for analysis... {}/{}", attempt + 1, attempts));
                        cx.notify();
                    })
                    .ok();
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                }
            }

            this.update_in(cx, move |this, window, cx| {
                this.busy = false;
                this.status = None;
                match found {
                    Some(report) => {
                        if let Some(data) = &report.data {
                            let mut entries = this.storage.history();
                            if let Some(entry) = entries.iter_mut().find(|e| e.hash == hash) {
                                entry.verdict = Some(data.attributes.last_analysis_stats.clone());
                                let _ = this.storage.save_history(&entries);
                            }
                        }
                        this.report = report.data.map(|data| ReportView {
                            attrs: data.attributes,
                            raw: report.raw.clone(),
                        });
                        if this.report.is_none() {
                            message_box(window, cx, "msg-empty", "Error", "Scan results could not be retrieved.");
                        }
                    }
                    None => message_box(
                        window,
                        cx,
                        "msg-pending",
                        "Scan submitted",
                        format!("The file was uploaded, but VirusTotal has not finished the analysis yet.\n\n{last_error}"),
                    ),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn reanalyse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || !self.has_key() {
            return;
        }
        let Some(file) = self.selected.clone() else { return };
        let hash = file.sha256.clone();
        self.busy = true;
        self.status = Some("Requesting reanalysis...".to_owned());
        cx.notify();

        let key = self.api_key.clone();
        let request_hash = hash.clone();
        let task = cx
            .background_executor()
            .spawn(async move { api::request_reanalysis(&key, &request_hash) });
        cx.spawn_in(window, async move |this, cx| {
            match task.await {
                Ok(()) => {
                    this.update_in(cx, |this, window, cx| {
                        this.poll_report(hash, 20, window, cx);
                    })
                    .ok();
                }
                Err(err) => {
                    this.update_in(cx, |_, window, cx| {
                        message_box(window, cx, "msg-reanalyse", "Error", format!("{err:#}"));
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn copy_text(&self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn detection_lines(&self) -> Vec<String> {
        let Some(report) = &self.report else { return Vec::new() };
        report
            .attrs
            .last_analysis_results
            .values()
            .filter(|r| r.category == "malicious" || r.category == "suspicious")
            .map(|r| format!("{}: {}", r.engine_name, result_of(r)))
            .collect()
    }

    fn all_lines(&self) -> Vec<String> {
        let Some(report) = &self.report else { return Vec::new() };
        report
            .attrs
            .last_analysis_results
            .values()
            .map(|r| format!("{} ({}): {}", r.engine_name, r.engine_version, result_of(r)))
            .collect()
    }

    fn view_raw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self
            .report
            .as_ref()
            .map(|r| r.raw.clone())
            .unwrap_or_default();
        let muted = cx.theme().muted_foreground;
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title("Raw report")
                .width(px(560.))
                .child(
                    div()
                        .max_h(px(380.))
                        .overflow_y_scrollbar()
                        .text_sm()
                        .text_color(muted)
                        .child(raw.clone()),
                )
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .child(Button::new("raw-ok").label("OK").on_click(|_, window, cx| window.close_dialog(cx))),
                )
        });
        self.menu = None;
    }

    fn open_api_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let input = self.api_input.clone();
        let weak = cx.weak_entity();
        let data_dir = self.data_dir.clone();
        let muted = cx.theme().muted_foreground;
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title("Api Key")
                .width(px(440.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_base().child("API key"))
                        .child(Input::new(&input).mask_toggle())
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(format!("Stored in: {data_dir}")),
                        ),
                )
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("key-cancel")
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("key-ok").primary().label("OK").on_click({
                                let handle = weak.clone();
                                move |_, window, cx| {
                                    if let Some(entity) = handle.upgrade() {
                                        entity.update(cx, |this, cx| this.save_key(window, cx));
                                    }
                                }
                            }),
                        ),
                )
        });
    }

    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.api_input.read(cx).value().to_string();
        self.api_key = key.clone();
        if let Err(err) = self.storage.save_api_key(&key) {
            message_box(window, cx, "msg-save-err", "Error", err.to_string());
        } else {
            window.close_dialog(cx);
            window.push_notification(
                Notification::success("Successfully set API key!").title("Success!"),
                cx,
            );
        }
        cx.notify();
    }

    fn delete_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = self.storage.delete_api_key() {
            message_box(window, cx, "msg-del-err", "Error", err.to_string());
            return;
        }
        self.api_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.api_key.clear();
        self.menu = None;
        window.push_notification(
            Notification::info("Successfully cleared API key!").title("Success!"),
            cx,
        );
        cx.notify();
    }

    fn clear_file(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.report = None;
        self.error = None;
        self.menu = None;
        cx.notify();
    }

    fn open_legal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        message_box(
            window,
            cx,
            "msg-legal",
            "Notice",
            "This application is an independent third-party client for VirusTotal. All trademarks belong to their respective owners. Software is provided \"as is\" without warranties.",
        );
    }

    fn quit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.quit();
    }

    // ------------------------------------------------------------------ views

    fn menu_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        div()
            .flex()
            .items_center()
            .h(px(34.))
            .gap(px(8.))
            .border_b_1()
            .border_color(t.border)
            .bg(t.background)
            .child(self.menu_button("menu-file", "File", Menu::File, cx))
            .child(self.menu_button("menu-options", "Options", Menu::Options, cx))
            .child(self.menu_button("menu-about", "About", Menu::About, cx))
    }

    fn menu_button(&self, id: &'static str, text: &'static str, kind: Menu, cx: &Context<Self>) -> Button {
        Button::new(id)
            .label(text)
            .px(px(6.))
            .text()
            .selected(self.menu == Some(kind))
            .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                this.menu = if this.menu == Some(kind) { None } else { Some(kind) };
                cx.notify();
            }))
    }

    fn dropdown(&self, window: &mut Window, cx: &Context<Self>) -> Option<impl IntoElement> {
        let kind = self.menu?;
        let t = cx.theme();
        let mut items = div()
            .absolute()
            .top(px(34.))
            .left(px(4.))
            .w(px(220.))
            .flex()
            .flex_col()
            .p(px(3.))
            .bg(palette::surface())
            .border_1()
            .border_color(t.border)
            .rounded(px(2.));

        match kind {
            Menu::File => {
                items = items
                    .child(self.menu_item("m-select", "Select file...", cx.listener(|this: &mut Self, _, window, cx| this.pick_file(window, cx))))
                    .child(self.menu_item("m-clear", "Clear file", cx.listener(|this: &mut Self, _, _, cx| this.clear_file(cx))))
                    .child(div().h(px(1.)).bg(t.border).my(px(3.)).mx(px(4.)))
                    .child(self.menu_item("m-quit", "Exit", cx.listener(|this: &mut Self, _, window, cx| this.quit(window, cx))));
            }
            Menu::Options => {
                items = items
                    .child(self.menu_item("m-api", "Api Key", cx.listener(|this: &mut Self, _, window, cx| this.open_api_dialog(window, cx))))
                    .child(self.menu_item("m-del-key", "Delete Api Key", cx.listener(|this: &mut Self, _, window, cx| this.delete_key(window, cx))));
            }
            Menu::About => {
                items = items.child(self.menu_item("m-legal", "Legal", cx.listener(|this: &mut Self, _, window, cx| this.open_legal(window, cx))));
            }
        }
        let _ = window;
        Some(items)
    }

    fn menu_item(
        &self,
        id: &'static str,
        text: &'static str,
        handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Button {
        Button::new(id)
            .label(text)
            .text()
            .w_full()
            .justify_start()
            .on_click(handler)
    }

    fn hash_row(&self, caption: &'static str, value: &str, cx: &Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(90.))
                    .text_sm()
                    .text_color(t.foreground)
                    .child(caption),
            )
            .child(field(value.to_owned(), t.border, t.foreground))
    }

    fn results(&self, _window: &mut Window, cx: &Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let stats = self.report.as_ref().map(|r| r.attrs.last_analysis_stats.clone());
        let detected = stats.as_ref().map(|s| s.malicious).unwrap_or(0);
        let total = stats.as_ref().map(stats_total).unwrap_or(0);
        let analysis_date = stats.as_ref().map(|_| self.report.as_ref().unwrap().attrs.last_analysis_date).unwrap_or(0);

        let headline = if self.busy {
            self.status.clone().unwrap_or_else(|| "Working...".to_owned())
        } else if let Some(date) = stats.as_ref().map(|_| analysis_date) {
            format!("Analysis result for {}", relative_date(date as u64))
        } else {
            "No analysis result yet".to_owned()
        };

        let mut root = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(
                        Icon::new(if self.busy {
                            IconName::LoaderCircle
                        } else if detected > 0 {
                            IconName::CircleX
                        } else {
                            IconName::CircleCheck
                        })
                        .with_size(px(18.))
                        .text_color(if detected > 0 { palette::danger() } else { palette::muted() }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(2.))
                            .child(div().text_sm().text_color(t.foreground).child(headline))
                            .when(stats.is_some(), |this| {
                                this.child(
                                    div()
                                        .text_lg()
                                        .font_semibold()
                                        .text_color(if detected > 0 { palette::danger() } else { palette::success() })
                                        .child(format!("{detected}/{total} security vendors flagged this file as malicious")),
                                )
                            }),
                    ),
            );

        let mut list = div()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .border_1()
            .border_color(t.border)
            .bg(palette::bg());

        if let Some(report) = &self.report {
            for result in report.attrs.last_analysis_results.values() {
                let flagged = result.category == "malicious" || result.category == "suspicious";
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_h(px(26.))
                        .border_b_1()
                        .border_color(palette::border().alpha(0.5))
                        .px(px(8.))
                        .child(
                            div()
                                .w(px(180.))
                                .text_sm()
                                .text_color(t.foreground)
                                .child(result.engine_name.clone()),
                        )
                        .child(
                            div()
                                .w(px(90.))
                                .text_sm()
                                .text_color(palette::muted())
                                .child(result.engine_version.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(if flagged { palette::danger() } else { palette::muted() })
                                .child(result_of(result)),
                        ),
                );
            }
        } else {
            list = list.child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(palette::muted())
                    .child(if self.busy { "Waiting for report..." } else { "Select a file to see the analysis" }),
            );
        }

        root = root.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(px(6.))
                .child(list)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .w(px(150.))
                        .child(self.side_button("copy-one", "Copy", cx.listener(|this, _, _, cx| {
                            let text = this.detection_lines().first().cloned().unwrap_or_default();
                            this.copy_text(text, cx);
                        })))
                        .child(self.side_button("copy-detects", "Copy detects", cx.listener(|this, _, _, cx| {
                            let text = this.detection_lines().join("\n");
                            this.copy_text(text, cx);
                        })))
                        .child(self.side_button("copy-all", "Copy all", cx.listener(|this, _, _, cx| {
                            let text = this.all_lines().join("\n");
                            this.copy_text(text, cx);
                        })))
                        .child(self.side_button("view-raw", "View raw report", cx.listener(|this, _, window, cx| this.view_raw(window, cx))))
                        .child(div().flex_1())
                        .child(
                            Button::new("reanalyse")
                                .label("Request reanalysis")
                                .disabled(self.busy || self.selected.is_none() || !self.has_key())
                                .on_click(cx.listener(|this, _, window, cx| this.reanalyse(window, cx))),
                        ),
                ),
        );

        if let Some(error) = &self.error {
            root = root.child(div().text_sm().text_color(palette::danger()).child(error.clone()));
        }
        root
    }

    fn side_button(&self, id: &'static str, text: &'static str, handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> Button {
        Button::new(id)
            .label(text)
            .disabled(self.report.is_none())
            .on_click(handler)
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let file_name = self
            .selected
            .as_ref()
            .map(|f| f.path.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (md5, sha1, sha256) = self
            .selected
            .as_ref()
            .map(|f| (f.md5.clone(), f.sha1.clone(), f.sha256.clone()))
            .unwrap_or_default();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.background)
            .text_color(t.foreground)
            .child(self.menu_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(16.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(label("File name:", px(90.), t.foreground))
                            .child(field(file_name, t.border, t.foreground))
                            .child(
                                Button::new("select")
                                    .label("Select...")
                                    .on_click(cx.listener(|this, _, window, cx| this.pick_file(window, cx))),
                            )
                            .child(
                                Button::new("scan")
                                    .label("Scan")
                                    .disabled(self.selected.is_none() || self.busy || !self.has_key())
                                    .on_click(cx.listener(|this, _, window, cx| this.scan(window, cx))),
                            ),
                    )
                    .child(self.hash_row("MD5:", &md5, cx))
                    .child(self.hash_row("SHA-1:", &sha1, cx))
                    .child(self.hash_row("SHA-256:", &sha256, cx))
                    .child(self.results(window, cx))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            .child(
                                Button::new("last-report")
                                    .label("Open last report on virustotal.com")
                                    .link()
                                    .disabled(self.selected.is_none())
                                    .on_click(cx.listener(|this, _, _, _cx| {
                                        if let Some(file) = &this.selected {
                                            open_url(&format!("https://www.virustotal.com/gui/file/{}", file.sha256));
                                        }
                                    })),
                            ),
                    ),
            )
            .children(self.dropdown(window, cx).map(|d| d.into_any_element()))
    }
}

fn result_of(result: &crate::models::AnalysisResult) -> String {
    if result.result.is_empty() {
        "Undetected".to_owned()
    } else {
        result.result.clone()
    }
}

fn stats_total(stats: &Verdict) -> u64 {
    stats.malicious
        + stats.suspicious
        + stats.harmless
        + stats.undetected
        + stats.timeout
        + stats.failure
}

fn message_box(
    window: &mut Window,
    cx: &mut App,
    id: &'static str,
    title: &'static str,
    body: impl Into<SharedString>,
) {
    let body = body.into();
    let color = cx.theme().foreground;
    let border = cx.theme().border;
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(SharedString::from(title))
            .width(px(460.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .border_1()
                    .border_color(border)
                    .p(px(8.))
                    .children(body.to_string().lines().map(|line| {
                        div()
                            .text_sm()
                            .text_color(color)
                            .child(line.to_owned())
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .child(Button::new(id).label("OK").on_click(|_, window, cx| window.close_dialog(cx))),
            )
    });
}

fn open_url(url: &str) {
    if let Err(err) = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn()
    {
        eprintln!("Could not open {url}: {err}");
    }
}
