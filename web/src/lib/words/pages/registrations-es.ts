import type { Guides, RegistrationWords } from '../../../shop/registration'

const guides: Guides = {
  google: [
    'Crea un proyecto en la consola de Google Cloud, con tu cuenta.',
    'Activa las API de Gmail, Calendar, Drive, Docs, Sheets y Slides.',
    'Activa también las API que Google hace para asistentes (MCP).',
    'En Público, elige. Solo tu cuenta: modo Personal, sin revisión ni aviso (no se puede cambiar después). Toda la casa: Externo, y después “Publicar la aplicación”.',
    'Gmail y Drive son permisos restringidos, y Calendar, Docs, Sheets y Slides son sensibles: para que cualquiera los use, Google revisa la aplicación. Una casa no lo necesita: publicada sin revisión muestra un aviso (sigue en “Avanzado”) y funciona para hasta 100 personas. En modo de prueba tampoco hay revisión, pero la sesión vence a los 7 días.',
    'Crea un cliente del tipo Aplicación web, marca “Usar este cliente para un agente con IA” y agrega esta dirección de retorno. Google solo acepta https o localhost, nunca un número IP.',
    'Copia el ID y el secreto del cliente y pégalos abajo.',
  ],
  github: [
    'Crea una OAuth App en los ajustes de desarrollador de GitHub. En “Homepage URL”, pon la dirección de este servidor.',
    'En “Authorization callback URL”, pon esta dirección de retorno.',
    'Regístrala, genera un secreto de cliente y pega aquí el Client ID y el secreto.',
  ],
  slack: [
    'En Slack API, elige “Create New App”, “From a manifest”, tu espacio de trabajo, y pega este manifiesto. La dirección de retorno tiene que ser https o localhost.',
    'En “Agents & AI Apps”, activa “Model Context Protocol”.',
    'Instala la aplicación en el espacio de trabajo (“Install App”). Solo las aplicaciones internas como esta, o las del directorio de Slack, pueden usar esta conexión.',
    'En “Basic Information”, copia el Client ID y el Client Secret y pégalos aquí.',
  ],
  slackChat: [
    'En Slack API, elige “Create New App”, “From a manifest”, tu espacio de trabajo, y pega este manifiesto.',
    'Instala la aplicación (“Install App”) y copia el “Bot User OAuth Token”, que empieza con xoxb-.',
    'En “Basic Information”, “App-Level Tokens”, genera un token con el permiso connections:write. Empieza con xapp-.',
  ],
  discord: [
    'En el portal de desarrolladores de Discord, crea una aplicación (“New Application”).',
    'En “Bot”, genera el token (“Reset Token”) y pégalo aquí. No hace falta ningún permiso privilegiado.',
    'En “OAuth2”, “URL Generator”, marca el alcance bot y los permisos View Channels, Send Messages, Create Public Threads, Send Messages in Threads, Attach Files y Read Message History. Abre la dirección que genera y agrega el bot a tu servidor.',
  ],
  onepassword: [
    'En 1Password, crea una bóveda solo para los bots y pon en ella los accesos, cada uno con la dirección de su sitio.',
    'Crea una cuenta de servicio que solo lea esa bóveda y copia su token.',
  ],
  bitwarden: [
    'En Bitwarden, crea una organización gratuita y una colección solo para los bots, y pon en ella los accesos con la dirección del sitio.',
    'En Settings, Security, Keys, mira tu clave de API: client_id y client_secret.',
    'Pega abajo el client_id, el client_secret y tu contraseña maestra.',
  ],
  protonpass: [
    'En Proton Pass, crea una bóveda solo para los bots y pon en ella los accesos con la dirección del sitio. El acceso para programas es de los planes de pago.',
    'Escribe el nombre de esa bóveda, guarda y entra en tu cuenta en la página de Proton. El acceso, de solo lectura y válido por un año, se crea automáticamente.',
  ],
}

const words: RegistrationWords = {
  missing: 'Falta el registro',
  ofHouse: 'Quien administra la casa tiene que registrarlo primero.',
  steps: 'El registro, paso a paso',
  open: 'Abrir',
  enterProton: 'Entrar en Proton',
  protonWaits: 'Entra en la página de Proton. Después, la bóveda se conecta automáticamente.',
  preparing: 'Preparando el programa de la bóveda.',
  copy: { redirect: 'Copiar la dirección de retorno', manifest: 'Copiar el manifiesto', origin: 'Copiar la dirección' },
  fields: {
    vaultName: 'Nombre de la bóveda de los bots',
    extraPassword: 'Contraseña extra de Pass (solo si creaste una)',
    clientId: 'Client ID',
    clientSecret: 'Client secret',
    botToken: 'Token del bot',
    appToken: 'Token de la app (empieza con xapp-)',
    token: 'Token de acceso',
    password: 'Contraseña maestra',
  },
  done: (shown: string) => `Registrado: ${shown}`,
  holds: (items: string) => (items === '1' ? '1 elemento en la bóveda' : `${items} elementos en la bóveda`),
  forget: 'Borrar el registro',
  forgetTitle: '¿Borrar el registro?',
  forgetText: (name: string) => `Se olvida lo que se escribió, y lo que dependía de eso se detiene hasta que ${name} se registre otra vez.`,
  whose: 'De quién es la bóveda',
  mine: 'Solo mía',
  house: 'De toda la casa',
  bots: 'Quién puede usar la bóveda',
  vaultNote: 'Una contraseña sale de la bóveda solo para llenar una página del sitio que nombra el elemento. Los bots nunca la ven.',
  chatNote: 'Los pedidos aparecen en el chat, con botones. Solo vale la respuesta de alguien que hayas unido.',
  guides,
}

export default words
