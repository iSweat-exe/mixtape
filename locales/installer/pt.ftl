# Textos do instalador. Mesmas chaves e mesmas { $variáveis } que en.ftl.

language-name = Português
language-label = Idioma

window-title-install = Instalação do mixtape
window-title-uninstall = Desinstalação do mixtape
window-minimize = Minimizar
window-close = Fechar

rail-label = Etapas
rail-install-0 = Boas-vindas
rail-install-1 = Opções
rail-install-2 = Instalação
rail-install-3 = Concluído
rail-uninstall-0 = Confirmação
rail-uninstall-1 = Desinstalação
rail-uninstall-2 = Concluído

sidebar-signed = Assinado e verificado
sidebar-unsigned = Versão de desenvolvimento, sem assinatura

channel-dev = dev
channel-alpha = alfa
channel-beta = beta
channel-rc = candidata a lançamento

welcome-title = Instalar o mixtape
welcome-title-update = Atualizar o mixtape
welcome-title-reinstall = Reinstalar o mixtape
welcome-title-downgrade = Instalar uma versão anterior
welcome-body = O player para Spotify, YouTube Music e SoundCloud, com playlists compartilhadas entre amigos. Nenhuma conta mixtape para criar.
welcome-body-update = A versão { $from } está instalada e será substituída pela { $to }. Suas configurações e playlists são mantidas.
welcome-body-reinstall = A versão { $version } já está instalada. Os arquivos serão substituídos; seus dados são mantidos.
welcome-body-downgrade = A versão { $from } está instalada, mas este instalador traz a versão anterior { $to }. Seus dados são mantidos, mas uma versão mais antiga pode não ler o que uma mais recente gravou.
stat-size = Tamanho
stat-duration = Duração
stat-duration-value = Menos de um minuto
stat-updates = Atualizações
stat-updates-value = Automáticas
welcome-folder = Pasta:
welcome-shortcuts = Atalhos na área de trabalho e no menu Iniciar
accept-before = Aceito a
accept-link = licença do projeto
accept-after = .

btn-customize = Personalizar
btn-cancel = Cancelar
btn-install = Instalar
btn-update = Atualizar
btn-reinstall = Reinstalar
btn-downgrade = Instalar mesmo assim
btn-back = Voltar
btn-finish = Concluir
btn-retry = Tentar novamente
btn-change-folder = Mudar de pasta
btn-copy-report = Copiar relatório
btn-copied = Relatório copiado
btn-uninstall = Desinstalar
btn-browse = Procurar…

options-title = Opções de instalação
options-folder = Pasta de instalação
options-space = { $size } necessários · { $free } livres em { $volume }
options-space-unknown = { $size } necessários
folder-issue-empty = Informe uma pasta.
folder-issue-not-absolute = O caminho deve ser completo, por exemplo C:\Users\voce\mixtape.
folder-issue-root = Escolha uma pasta, não a raiz de um disco.
folder-issue-invalid-chars = Este caminho contém caracteres que o Windows não aceita.
folder-issue-unnormalized = O caminho não deve conter "." nem "..".
folder-issue-is-file = Já existe um arquivo com este nome.
options-system = Integração com o sistema
opt-desktop = Atalho na área de trabalho
opt-start = Atalho no menu Iniciar
opt-boot = Iniciar com o Windows
opt-boot-hint = para ficar acessível aos seus amigos
opt-protocol = Abrir links mixtape://
opt-protocol-hint = convites de playlists
options-services = Serviços incluídos
svc-spotify-hint = Reprodução com Premium. Módulo não oficial.
svc-ytmusic-hint = Busca sem conta.
svc-soundcloud-hint = Audição pública, sem conta.

progress-title-install = Instalando
progress-title-uninstall = Desinstalando
progress-subtitle = Você pode continuar usando o computador.
time-almost = quase pronto
time-seconds = cerca de { $n } s
time-minutes = cerca de { $n } min
details-show = Mostrar detalhes
details-hide = Ocultar detalhes
task-install-0 = Verificando a assinatura
task-install-1 = Copiando os arquivos
task-install-2 = Criando os atalhos
task-install-3 = Registrando os links mixtape://
task-install-4 = Limpando
task-uninstall-0 = Verificando o mixtape
task-uninstall-1 = Removendo os atalhos
task-uninstall-2 = Removendo os arquivos
task-uninstall-3 = Limpando o registro

done-title-install = O mixtape está instalado
done-title-update = O mixtape está atualizado
done-body = Na primeira abertura, você escolherá seus serviços e seu idioma. Os links de convite dos seus amigos abrirão o mixtape diretamente.
done-launch = Abrir o mixtape agora
done-title-uninstall = O mixtape foi desinstalado
done-body-uninstall = O aplicativo e seus atalhos foram removidos. Suas playlists compartilhadas continuam com seus amigos.
done-body-uninstall-kept = O aplicativo e seus atalhos foram removidos. Seus dados continuam neste dispositivo.

error-title-install = Não foi possível concluir a instalação
error-title-uninstall = Não foi possível concluir a desinstalação
error-code = código { $code }
error-message-access-denied = A pasta escolhida está protegida contra gravação. Nada foi alterado no seu computador.
error-message-in-use = Um arquivo está em uso pelo mixtape. Feche-o e tente novamente. Nada foi alterado no seu computador.
error-message-disk-full = Não há espaço suficiente no disco. Nada foi alterado no seu computador.
error-message-signature = O arquivo do instalador foi alterado ou não está assinado. Baixe-o novamente do site oficial.
error-message-payload = O arquivo do instalador está ilegível ou corrompido. Baixe-o novamente.
error-message-registry = O registro do mixtape no Windows falhou. Nada foi alterado no seu computador.
error-message-not-installed = Nenhuma instalação do mixtape foi encontrada aqui. Nada foi removido.
error-message-bad-folder = Não é possível criar a pasta escolhida. Escolha outra. Nada foi alterado no seu computador.
error-message-other = Um erro inesperado interrompeu a operação. Nada foi alterado no seu computador.
error-detail-access-denied = Acesso negado: { $path }
error-detail-in-use = Arquivo em uso: { $path }
error-detail-disk-full = Espaço insuficiente: { $path }
error-detail-signature = Assinatura inválida: { $path }
error-detail-payload = Pacote ilegível: { $path }
error-detail-registry = Falha ao gravar no registro: { $path }
error-detail-not-installed = Não é uma instalação: { $path }
error-detail-bad-folder = Pasta inválida: { $path }
error-detail-other = Erro: { $path }

uninstall-title = Desinstalar o mixtape
uninstall-body = O aplicativo e seus atalhos serão removidos. Suas playlists compartilhadas continuam com seus amigos.
keep-title = Manter meus dados neste dispositivo
keep-body = Playlists, temas e chave do dispositivo. Uma reinstalação os encontrará de volta.
keep-warning = Suas playlists locais serão perdidas. A chave deste dispositivo será retirada das suas playlists compartilhadas.

unit-kb = KB
unit-mb = MB
unit-gb = GB
unit-decimal = ,
