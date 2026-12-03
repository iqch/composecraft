# ComposeCraft R101 — Python Console / PySide6 in embedded Python

## Причины

- Многострочная команда `import sys` и `print(sys.path)` выполнялась успешно. Перед `exec` оболочка пробовала `compile(..., "eval")`, где `import` ожидаемо вызывал SyntaxError. Когда настоящий `ImportError` происходил внутри `exec`, traceback показывал исключение из стадии `eval` как контекст, создавая ложную диагностику.
- `sys.path` содержит пакеты Python 3.14.6, но в Windows для загрузки нативных `.pyd` нужны пути поиска DLL. Встраивание Python в `composecraft.exe` не гарантирует тех же путей загрузчика, что у `python.exe`.

## Изменения

- `_repl` выполняет `exec` за пределами `except SyntaxError`, сохраняя вывод выражений и настоящих синтаксических ошибок, но не показывая ожидаемую промежуточную ошибку как причину `ImportError`.
- Bootstrap регистрирует Windows DLL search directories для установленных `shiboken6` и `PySide6` через `os.add_dll_directory` до первого пользовательского импорта, не импортируя PySide6 преждевременно. Хендлы сохраняются на время процесса. Дополнительно учитываются каталоги `PySide6/Qt/bin` и `PySide6/Qt/lib` только при их наличии.
- Не меняет `PATH`, `sys.path`, Python installation, Qt binding, Craft Compositor или `Cargo.lock`.

## Проверено

- Python-синтаксис встроенного Bootstrap успешно проверен (`compile`).
- Исполнение Bootstrap с заглушкой ComposeCraft, многострочный `import` и исключение: нет ложного `SyntaxError` в цепочке.
- Выражение `2+3`: корректный результат `5`; действительно некорректный исходник даёт `SyntaxError`.
- ZIP: тест целостности и пути вложений проверяются при упаковке.

## Не проверено

- Windows DLL-загрузчик, фактический импорт PySide6/Shiboken внутри ComposeCraft; Cargo и Rust toolchain здесь отсутствуют.
- Если пакет имеет бинарную несовместимость или отсутствуют системные DLL (например, MSVC runtime), одно только добавление каталогов не решит проблему. В таком случае нужна точная диагностика отсутствующей DLL без переустановки Python.
