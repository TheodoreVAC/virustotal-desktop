<div align="center">

# VirusTotal Desktop

Клиент VirusTotal для Windows. Тёмный интерфейс, Rust, GPUI.

[![Скачать v1.0.0](https://img.shields.io/badge/v1.0.0-скачать_exe-2F81F7?style=for-the-badge)](https://github.com/TheodoreVAC/virustotal-desktop/releases/download/v1.0.0/virustotal-desktop-rs.exe)

</div>

![Интерфейс приложения](docs/screenshot.png)

## Что делает

Выбирает файл, локально считает MD5, SHA-1 и SHA-256, отправляет файл в VirusTotal и дожидается готового отчёта. В окне видны вердикт и все антивирусы с версиями и названиями обнаруженных угроз.

Результаты можно скопировать по отдельности или целиком, открыть сырой JSON, запросить повторный анализ и перейти к отчёту на сайте VirusTotal.

## API-ключ

Без ключа приложение не загрузит файл. Получить его можно бесплатно: [virustotal.com/gui/join-us](https://www.virustotal.com/gui/join-us).

Ключ вставляется в меню `Options → Api Key`. Вместе с историей он хранится в `%APPDATA%\VirustotalDesktop\virustotal-desktop-rs\config\`.

## Сборка

Нужны Windows и Rust stable.

```powershell
git clone https://github.com/TheodoreVAC/virustotal-desktop.git
cd virustotal-desktop
cargo build --release
.\target\release\virustotal-desktop-rs.exe
```

Готовый бинарник также лежит в [Releases](https://github.com/TheodoreVAC/virustotal-desktop/releases/tag/v1.0.0).

## Из чего собрано

| Часть | Что используется |
|---|---|
| Интерфейс | GPUI (`gpui-kit`) |
| Запросы | reqwest, системный прокси |
| Хеши | sha2, sha1, md-5 |
| Хранение | serde, serde_json, directories |
| Иконка | вшивается в exe через `build.rs` |

Сторонний клиент, с VirusTotal никак не связан.
