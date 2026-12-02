# Textos del instalador. Mismas claves y mismas { $variables } que en.ftl.

language-name = Español
language-label = Idioma

window-title-install = Instalación de mixtape
window-title-uninstall = Desinstalación de mixtape
window-minimize = Minimizar
window-close = Cerrar

rail-label = Pasos
rail-install-0 = Bienvenida
rail-install-1 = Opciones
rail-install-2 = Instalación
rail-install-3 = Terminado
rail-uninstall-0 = Confirmación
rail-uninstall-1 = Desinstalación
rail-uninstall-2 = Terminado

sidebar-signed = Firmado y verificado
sidebar-unsigned = Versión de desarrollo, sin firmar

channel-dev = dev
channel-alpha = alfa
channel-beta = beta
channel-rc = versión candidata

welcome-title = Instalar mixtape
welcome-title-update = Actualizar mixtape
welcome-title-reinstall = Reinstalar mixtape
welcome-title-downgrade = Instalar una versión anterior
welcome-body = El reproductor para Spotify, YouTube Music y SoundCloud, con listas compartidas entre amigos. No hace falta crear ninguna cuenta de mixtape.
welcome-body-update = La versión { $from } está instalada y se sustituirá por la { $to }. Tus ajustes y tus listas se conservan.
welcome-body-reinstall = La versión { $version } ya está instalada. Sus archivos se sustituirán; tus datos se conservan.
welcome-body-downgrade = La versión { $from } está instalada, pero este instalador lleva la versión anterior { $to }. Tus datos se conservan, aunque una versión más antigua puede no leer lo que escribió una más reciente.
stat-size = Tamaño
stat-duration = Duración
stat-duration-value = Menos de un minuto
stat-updates = Actualizaciones
stat-updates-value = Automáticas
welcome-folder = Carpeta:
welcome-shortcuts = Accesos directos en el escritorio y en el menú Inicio
accept-before = Acepto la
accept-link = licencia del proyecto
accept-after = .

btn-customize = Personalizar
btn-cancel = Cancelar
btn-install = Instalar
btn-update = Actualizar
btn-reinstall = Reinstalar
btn-downgrade = Instalar de todos modos
btn-back = Atrás
btn-finish = Finalizar
btn-retry = Reintentar
btn-change-folder = Cambiar de carpeta
btn-copy-report = Copiar informe
btn-copied = Informe copiado
btn-uninstall = Desinstalar
btn-browse = Examinar…

options-title = Opciones de instalación
options-folder = Carpeta de instalación
options-space = { $size } necesarios · { $free } libres en { $volume }
options-space-unknown = { $size } necesarios
folder-issue-empty = Indica una carpeta.
folder-issue-not-absolute = La ruta debe ser completa, por ejemplo C:\Users\tu\mixtape.
folder-issue-root = Elige una carpeta, no la raíz de un disco.
folder-issue-invalid-chars = Esta ruta contiene caracteres que Windows no admite.
folder-issue-unnormalized = La ruta no debe contener "." ni "..".
folder-issue-is-file = Ya existe un archivo con este nombre.
options-system = Integración con el sistema
opt-desktop = Acceso directo en el escritorio
opt-start = Acceso directo en el menú Inicio
opt-boot = Iniciar con Windows
opt-boot-hint = para seguir localizable por tus amigos
opt-protocol = Abrir enlaces mixtape://
opt-protocol-hint = invitaciones a listas
options-services = Servicios incluidos
svc-spotify-hint = Reproducción con Premium. Módulo no oficial.
svc-ytmusic-hint = Búsqueda sin cuenta.
svc-soundcloud-hint = Escucha pública, sin cuenta.

progress-title-install = Instalando
progress-title-uninstall = Desinstalando
progress-subtitle = Puedes seguir usando tu ordenador.
time-almost = casi listo
time-seconds = unos { $n } s
time-minutes = unos { $n } min
details-show = Mostrar detalles
details-hide = Ocultar detalles
task-install-0 = Verificando la firma
task-install-1 = Copiando los archivos
task-install-2 = Creando los accesos directos
task-install-3 = Registrando los enlaces mixtape://
task-install-4 = Limpiando
task-uninstall-0 = Comprobando mixtape
task-uninstall-1 = Quitando los accesos directos
task-uninstall-2 = Eliminando los archivos
task-uninstall-3 = Limpiando el registro

done-title-install = mixtape está instalado
done-title-update = mixtape está actualizado
done-body = En el primer inicio elegirás tus servicios y tu idioma. Los enlaces de invitación de tus amigos abrirán mixtape directamente.
done-launch = Abrir mixtape ahora
done-title-uninstall = mixtape se ha desinstalado
done-body-uninstall = Se han eliminado la aplicación y sus accesos directos. Tus listas compartidas siguen con tus amigos.
done-body-uninstall-kept = Se han eliminado la aplicación y sus accesos directos. Tus datos siguen en este dispositivo.

error-title-install = No se pudo completar la instalación
error-title-uninstall = No se pudo completar la desinstalación
error-code = código { $code }
error-message-access-denied = La carpeta elegida está protegida contra escritura. No se ha cambiado nada en tu ordenador.
error-message-in-use = mixtape está usando un archivo. Ciérralo y vuelve a intentarlo. No se ha cambiado nada en tu ordenador.
error-message-disk-full = No hay espacio suficiente en el disco. No se ha cambiado nada en tu ordenador.
error-message-signature = El archivo del instalador está alterado o no está firmado. Vuelve a descargarlo desde el sitio oficial.
error-message-payload = El archivo del instalador es ilegible o está dañado. Vuelve a descargarlo.
error-message-registry = No se pudo registrar mixtape en Windows. No se ha cambiado nada en tu ordenador.
error-message-not-installed = No se encontró ninguna instalación de mixtape aquí. No se ha eliminado nada.
error-message-bad-folder = No se puede crear la carpeta elegida. Elige otra. No se ha cambiado nada en tu ordenador.
error-message-other = Un error inesperado interrumpió la operación. No se ha cambiado nada en tu ordenador.
error-detail-access-denied = Acceso denegado: { $path }
error-detail-in-use = Archivo en uso: { $path }
error-detail-disk-full = Espacio insuficiente: { $path }
error-detail-signature = Firma no válida: { $path }
error-detail-payload = Paquete ilegible: { $path }
error-detail-registry = No se pudo escribir en el registro: { $path }
error-detail-not-installed = No es una instalación: { $path }
error-detail-bad-folder = Carpeta no válida: { $path }
error-detail-other = Error: { $path }

uninstall-title = Desinstalar mixtape
uninstall-body = Se eliminarán la aplicación y sus accesos directos. Tus listas compartidas siguen con tus amigos.
keep-title = Conservar mis datos en este dispositivo
keep-body = Listas, temas y clave del dispositivo. Una reinstalación los recuperará.
keep-warning = Se perderán tus listas locales. La clave de este dispositivo se retirará de tus listas compartidas.

unit-kb = KB
unit-mb = MB
unit-gb = GB
unit-decimal = ,
