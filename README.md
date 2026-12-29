# Windows Control Center

Личный центр управления Windows на Rust (egui).

## Сборка на Windows

1. Установите Rust 1.95 или новее: https://rustup.rs (установщик предложит поставить C++ Build Tools).
2. В папке проекта:

       cargo run --release

Готовый файл: `target\release\wcc.exe`.

## Разделы

| Раздел | Что делает |
|---|---|
| Dashboard | CPU, память, диски, сеть, краткая сводка проблем |
| Processes | поиск, сортировка, завершение процесса с подтверждением, «Показать файл» |
| Performance | графики за 2 минуты, ядра, подкачка, диски, сеть, GPU, температуры |
| Startup | ключи Run и папки автозагрузки, обратимое отключение |
| Storage | размер папок, 100 крупнейших файлов, типы файлов (только чтение) |
| Network | адаптеры, TCP/UDP соединения и порты с именами процессов |
| Tweaks | настройки текущего пользователя с возвратом к исходному значению |
| Diagnostics | диски, память, CPU, аптайм, интернет, Temp, перезагрузка, автозагрузка, журнал ошибок |

## Меры безопасности

- Критические системные процессы (и сама программа) не завершаются.
- Перед завершением проверяется, что PID всё ещё принадлежит тому же процессу.
- Автозагрузка отключается через `StartupApproved`, как в диспетчере задач; записи не удаляются.
- Tweaks пишут только в `HKCU`. Исходные значения: `%APPDATA%\wcc\tweaks-backup.txt`.
- Программа не удаляет файлы пользователя.

## Ограничения

- Для автозагрузки «для всех» нужен запуск от администратора.
- Службы и планировщик задач в разделе Startup не показаны.
- Температуры и загрузка GPU зависят от железа и драйверов и могут быть недоступны.

## Где что лежит

- `src/monitor.rs` — фоновый сбор метрик.
- `src/sys/` — вся работа с ОС.
- `src/ui/` — по файлу на раздел.

Тесты: `cargo test`.
Боже, храни вайбкод.

God save vibe coding.

Gott schütze das Vibe-Coding.

Dieu protège le vibe coding.

Dios proteja el vibe coding.

Dio protegga il vibe coding.

Deus proteja o vibe coding.

Deus salve o vibe coding.

上帝保佑氛围编程。

神よ、バイブコーディングを守りたまえ。

신이시여, 바이브 코딩을 지켜주소서.

भगवान वाइब कोडिंग की रक्षा करें।

ليحفظ الله البرمجة بالـ Vibe.

Tanrı vibe coding'i korusun.

Boże, chroń vibe coding.

Боже, бережи вайбкод.

God bescherm het vibe-coderen.

Gud bevare vibe coding.

Gud bevare vibe-koding.

Gud bevare vibe coding.

Jumala varjelkoon vibe-koodausta.

Θεέ μου, προστάτευε το vibe coding.

Bože, ochraňuj vibe coding.

Bože, ochraňuj vibe coding.

Doamne, ocrotește vibe coding-ul.

Isten óvja a vibe codingot.

Tuhan, lindungilah vibe coding.

Chúa phù hộ cho vibe coding.

ขอพระเจ้าคุ้มครองไวบ์โค้ดดิ้ง

אלוהים, שמור על וייב קודינג.

خدا وایب کدنویسی را حفظ کند.

ঈশ্বর ভাইব কোডিং রক্ষা করুন।

خدا وائِب کوڈنگ کی حفاظت کرے۔

Tuhan, lindungilah vibe coding.

Diyos, ingatan ang vibe coding.

God beskerm vibe coding.

Bože, čuvaj vibe coding.

Боже, чувај вајбкодинг.

Боже, пази вайбкодинга.

Dieve, saugok vibe coding.
