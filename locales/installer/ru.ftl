# Тексты установщика. Те же ключи и те же { $переменные }, что в en.ftl.

language-name = Русский
language-label = Язык

window-title-install = Установка mixtape
window-title-uninstall = Удаление mixtape
window-minimize = Свернуть
window-close = Закрыть

rail-label = Шаги
rail-install-0 = Добро пожаловать
rail-install-1 = Параметры
rail-install-2 = Установка
rail-install-3 = Готово
rail-uninstall-0 = Подтверждение
rail-uninstall-1 = Удаление
rail-uninstall-2 = Готово

sidebar-signed = Подписано и проверено
sidebar-unsigned = Сборка для разработки, без подписи

channel-dev = dev
channel-alpha = альфа
channel-beta = бета
channel-rc = релиз-кандидат

welcome-title = Установить mixtape
welcome-title-update = Обновить mixtape
welcome-title-reinstall = Переустановить mixtape
welcome-title-downgrade = Установить более раннюю версию
welcome-body = Плеер для Spotify, YouTube Music и SoundCloud с плейлистами, которыми делятся друзья. Создавать учётную запись mixtape не нужно.
welcome-body-update = Установлена версия { $from }, её заменит версия { $to }. Настройки и плейлисты сохранятся.
welcome-body-reinstall = Версия { $version } уже установлена. Её файлы будут заменены; ваши данные сохранятся.
welcome-body-downgrade = Установлена версия { $from }, но этот установщик содержит более раннюю версию { $to }. Данные сохранятся, однако старая версия может не прочитать то, что записала новая.
stat-size = Размер
stat-duration = Время
stat-duration-value = Меньше минуты
stat-updates = Обновления
stat-updates-value = Автоматические
welcome-folder = Папка:
welcome-shortcuts = Ярлыки на рабочем столе и в меню «Пуск»
accept-before = Я принимаю
accept-link = лицензию проекта
accept-after = .

btn-customize = Настроить
btn-cancel = Отмена
btn-install = Установить
btn-update = Обновить
btn-reinstall = Переустановить
btn-downgrade = Всё равно установить
btn-back = Назад
btn-finish = Готово
btn-retry = Повторить
btn-change-folder = Сменить папку
btn-copy-report = Скопировать отчёт
btn-copied = Отчёт скопирован
btn-uninstall = Удалить
btn-browse = Обзор…

options-title = Параметры установки
options-folder = Папка установки
options-space = Нужно { $size } · свободно { $free } на { $volume }
options-space-unknown = Нужно { $size }
folder-issue-empty = Укажите папку.
folder-issue-not-absolute = Путь должен быть полным, например C:\Users\you\mixtape.
folder-issue-root = Выберите папку, а не корень диска.
folder-issue-invalid-chars = В пути есть символы, недопустимые в Windows.
folder-issue-unnormalized = Путь не должен содержать «.» или «..».
folder-issue-is-file = Файл с таким именем уже существует.
options-system = Интеграция с системой
opt-desktop = Ярлык на рабочем столе
opt-start = Ярлык в меню «Пуск»
opt-boot = Запускать вместе с Windows
opt-boot-hint = чтобы друзья могли вас найти
opt-protocol = Открывать ссылки mixtape://
opt-protocol-hint = приглашения в плейлисты
options-services = Включённые сервисы
svc-spotify-hint = Воспроизведение с Premium. Неофициальный модуль.
svc-ytmusic-hint = Поиск без аккаунта.
svc-soundcloud-hint = Публичное прослушивание без аккаунта.

progress-title-install = Идёт установка
progress-title-uninstall = Идёт удаление
progress-subtitle = Можно продолжать работать на компьютере.
time-almost = почти готово
time-seconds = около { $n } с
time-minutes = около { $n } мин
details-show = Показать подробности
details-hide = Скрыть подробности
task-install-0 = Проверка подписи
task-install-1 = Копирование файлов
task-install-2 = Создание ярлыков
task-install-3 = Регистрация ссылок mixtape://
task-install-4 = Очистка
task-uninstall-0 = Проверка mixtape
task-uninstall-1 = Удаление ярлыков
task-uninstall-2 = Удаление файлов
task-uninstall-3 = Очистка реестра

done-title-install = mixtape установлен
done-title-update = mixtape обновлён
done-body = При первом запуске вы выберете сервисы и язык. Ссылки-приглашения от друзей будут открывать mixtape напрямую.
done-launch = Запустить mixtape сейчас
done-title-uninstall = mixtape удалён
done-body-uninstall = Приложение и его ярлыки удалены. Общие плейлисты остаются у ваших друзей.
done-body-uninstall-kept = Приложение и его ярлыки удалены. Ваши данные остались на этом устройстве.

error-title-install = Не удалось завершить установку
error-title-uninstall = Не удалось завершить удаление
error-code = код { $code }
error-message-access-denied = Выбранная папка защищена от записи. На вашем компьютере ничего не изменено.
error-message-in-use = Файл используется mixtape. Закройте его и повторите попытку. На вашем компьютере ничего не изменено.
error-message-disk-full = На диске недостаточно места. На вашем компьютере ничего не изменено.
error-message-signature = Файл установщика изменён или не подписан. Скачайте его заново с официального сайта.
error-message-payload = Файл установщика нечитаем или повреждён. Скачайте его заново.
error-message-registry = Не удалось зарегистрировать mixtape в Windows. На вашем компьютере ничего не изменено.
error-message-not-installed = Установка mixtape здесь не найдена. Ничего не удалено.
error-message-bad-folder = Не удаётся создать выбранную папку. Выберите другую. На вашем компьютере ничего не изменено.
error-message-other = Непредвиденная ошибка прервала операцию. На вашем компьютере ничего не изменено.
error-detail-access-denied = Отказано в доступе: { $path }
error-detail-in-use = Файл используется: { $path }
error-detail-disk-full = Недостаточно места: { $path }
error-detail-signature = Недействительная подпись: { $path }
error-detail-payload = Пакет нечитаем: { $path }
error-detail-registry = Не удалось записать в реестр: { $path }
error-detail-not-installed = Это не установка: { $path }
error-detail-bad-folder = Недопустимая папка: { $path }
error-detail-other = Ошибка: { $path }

uninstall-title = Удалить mixtape
uninstall-body = Приложение и его ярлыки будут удалены. Общие плейлисты остаются у ваших друзей.
keep-title = Сохранить мои данные на этом устройстве
keep-body = Плейлисты, темы и ключ устройства. При повторной установке они найдутся.
keep-warning = Ваши локальные плейлисты будут потеряны. Ключ этого устройства будет убран из ваших общих плейлистов.

unit-kb = КБ
unit-mb = МБ
unit-gb = ГБ
unit-decimal = ,
