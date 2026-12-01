# Nova Translate

Редактор текстовой локализации Nova на Rust + Tauri 2 + Svelte 5 + TypeScript. Оригинальная игра не распространяется.

## Использование
1. Распаковать свою копию Nova V3.1.
2. В приложении выбрать «Импорт игры» и файл Data/messages_game.dat.
3. Открыть translations/ru/project.ru.json или сохранить новый JSON-проект.
4. Переводить строки, начиная с фильтра «Требуют работы». Каждый сохранённый статус записывается в JSON, предыдущая версия — в .bak. Коммитить JSON для совместной работы.
5. «Собрать DAT» создаёт отдельный messages_russian_game.dat, **не** готовый устанавливаемый русификатор. Подключение языка и шрифта в игре ещё не выполнено.

## Разработка
Windows: Rust stable (MSVC), Node 22, WebView2, Visual Studio Build Tools с C++ desktop workload.
```sh
npm install
npm run tauri dev
cargo test -p nova-core
npm run tauri build -- --no-bundle
```
CI собирает Windows EXE и выполняет базовые тесты. Артефакт доступен в Actions после успешной сборки. См. [прогресс](docs/PROGRESS.md). Сборка и совместимость с самой игрой пока требуют проверки.
