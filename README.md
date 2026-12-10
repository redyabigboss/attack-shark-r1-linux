<p align="center"><img src="packaging/attack-shark-r1-linux.png" width="112" alt="Attack Shark R1 Linux"></p>

# Attack Shark R1 Linux — настройка мыши

Нативный клиент для мыши **Attack Shark R1** (приёмник 2.4 ГГц `1d57:fa60`, провод `1d57:fa61`).
Заменяет вендорскую программу под Windows: DPI, герцовка, питание, карта кнопок, заряд.
Rust, hidraw, egui. Без Wine, без Electron, без веб-обёрток.

Версия 1.0.0. Документация: [протокол](docs/PROTOCOL.md) · [функции и статусы](docs/FEATURES.md) · [журнал работ](docs/STATUS.md).

![DPI](docs/screens/dpi.png)

| Герцы | Питание |
|---|---|
| ![Герцы](docs/screens/polling.png) | ![Питание](docs/screens/power.png) |

| Кнопки | О программе |
|---|---|
| ![Кнопки](docs/screens/buttons.png) | ![О программе](docs/screens/about.png) |

## Что делает

| Раздел | Состояние |
|---|---|
| 8 стадий DPI, цвет стадии, активная стадия, угловая привязка, контроль пульсации, сброс | работает на железе |
| 125 / 250 / 500 / 1000 Гц | работает на железе |
| Глубокий сон, время реакции кнопок, заряд в процентах | чтение подтверждено, глубокий сон не проверен |
| Карта кнопок, 18 слотов, 37 действий | работает на железе |
| EN / RU | переключатель в шапке |
| Подсветка | нет вкладки: мышь её не трогает, значения остаются как в мыши |
| Профили, макросы, Motion Sync, высота поднятия | не сделано, причины в `docs/FEATURES.md` |

## Установка

Правило для доступа к устройству без root:

```bash
sudo cp udev/99-attack-shark-r1-linux.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Переподключить приёмник. Проверка:

```bash
./target/release/asr1 status
```

## Запуск

```bash
cargo build --release
./target/release/attack-shark-r1-linux
./target/release/asr1 status
```

Готовый AppImage: `dist/AttackSharkR1Linux-x86_64.AppImage` (собирается `scripts/build-appimage.sh`).

```bash
chmod +x AttackSharkR1Linux-x86_64.AppImage
./AttackSharkR1Linux-x86_64.AppImage
```

## Консоль

```bash
asr1 status
asr1 dpi --stages 800,1600,3200 --active 2
asr1 polling 500
asr1 power --sleep 5 --deep-sleep 15 --debounce 4
asr1 save
asr1 config
asr1 apply
```

## Сборка и проверки

```bash
cargo build --release
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

```
crates/protocol   сборка и разбор пакетов, таблица DPI, контрольные суммы, тесты на живых байтах
crates/device     hidraw, ioctl, поиск коллекции по дескриптору
crates/cli        asr1
crates/gui        attack-shark-r1-linux, egui + eframe (glow), X11 и Wayland
```

## Ограничения

- Только R1 (`MS_3`).
- Нужен доступ к vendor-коллекции (интерфейс 2), узел `hidrawN` зависит от машины.
- Проводной режим определяется по PID, короткое рукопожатие 100 мс на живом проводе не проверялось.
- BLE не поддерживается: это GATT, а не hidraw.
- Профили и макросы не реализованы.

## Лицензия

MIT, файл `LICENSE`. Шрифт Inter — OFL, `packaging/fonts/OFL.txt`.
Изображения вендорской программы в проект не входят.
