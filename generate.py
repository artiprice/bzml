import os

# Имя итогового файла
OUTPUT_FILE = "all_project_code.txt"

# 1. Папки, которые нужно ИГНОРИРОВАТЬ
EXCLUDE_DIRS = {
    'target',
    'build',
    'dist',
    'node_modules',
    'venv',
    '.venv',
    'env',
    '.git',
    '__pycache__',
    '.idea',
    '.vscode',
    '.next',
    '.nuxt',
    'coverage',
    'out',
    '.turbo',
    '.cache',
    '.gradle',
    'data'
}

# 2. Конкретные ФАЙЛЫ, которые нужно ИГНОРИРОВАТЬ (lock-файлы, системный мусор)
EXCLUDE_FILES = {
    # Lock-файлы пакетов и зависимостей
    'Cargo.lock',
    'package-lock.json',
    'yarn.lock',
    'pnpm-lock.yaml',
    'poetry.lock',
    'Pipfile.lock',
    'composer.lock',
    'Gemfile.lock',
    'flake.lock',
    'mix.lock',

    # Системные, локальное окружение и кэш файлы
    '.DS_Store',
    'Thumbs.db',
    'desktop.ini',
    'tsconfig.tsbuildinfo',
    '.env',
    
    # Сам итоговый файл
    OUTPUT_FILE
}

# 3. Расширения файлов, которые не нужно читать
EXCLUDE_EXTS = {
    # Картинки и медиа
    '.png', '.jpg', '.jpeg', '.gif', '.ico', '.svg', '.webp', '.mp3', '.mp4',
    # Архивы и бинарники
    '.pdf', '.zip', '.tar', '.gz', '.7z', '.rar',
    '.exe', '.dll', '.so', '.dylib', '.pyc', '.class', '.o', '.a',
    # Базы данных и шрифты
    '.db', '.sqlite', '.sqlite3', '.ttf', '.woff', '.woff2',
    # Логи и временные файлы
    '.log', '.tmp', '.swp', '.bak'
}

def collect_project_code(root_dir='.'):
    with open(OUTPUT_FILE, 'w', encoding='utf-8') as outfile:
        for dirpath, dirnames, filenames in os.walk(root_dir):
            # Пропускаем ненужные папки
            dirnames[:] = [d for d in dirnames if d not in EXCLUDE_DIRS]

            for filename in filenames:
                # 1. Пропускаем по точному имени (lock-файлы, .DS_Store и т.д.)
                if filename in EXCLUDE_FILES:
                    continue

                # 2. Пропускаем по расширению (.png, .log, .zip и т.д.)
                _, ext = os.path.splitext(filename)
                if ext.lower() in EXCLUDE_EXTS:
                    continue

                file_path = os.path.join(dirpath, filename)
                rel_path = os.path.relpath(file_path, root_dir)

                # Формат вывода: - path
                outfile.write(f"- {rel_path}\n\n")

                try:
                    with open(file_path, 'r', encoding='utf-8', errors='replace') as infile:
                        outfile.write(infile.read())
                        outfile.write("\n\n")
                except Exception as e:
                    outfile.write(f"[Не удалось прочитать файл: {e}]\n\n")

    print(f"Готово! Данные записаны в {OUTPUT_FILE}")

if __name__ == '__main__':
    collect_project_code()
