import appWindow from 'lucide-static/icons/app-window.svg?raw'
import archive from 'lucide-static/icons/archive.svg?raw'
import arrowDown from 'lucide-static/icons/arrow-down.svg?raw'
import arrowRight from 'lucide-static/icons/arrow-right.svg?raw'
import arrowUp from 'lucide-static/icons/arrow-up.svg?raw'
import bell from 'lucide-static/icons/bell.svg?raw'
import bookOpen from 'lucide-static/icons/book-open.svg?raw'
import calendarClock from 'lucide-static/icons/calendar-clock.svg?raw'
import chartColumn from 'lucide-static/icons/chart-column.svg?raw'
import check from 'lucide-static/icons/check.svg?raw'
import chevronDown from 'lucide-static/icons/chevron-down.svg?raw'
import chevronLeft from 'lucide-static/icons/chevron-left.svg?raw'
import chevronRight from 'lucide-static/icons/chevron-right.svg?raw'
import chevronsUpDown from 'lucide-static/icons/chevrons-up-down.svg?raw'
import clock from 'lucide-static/icons/clock.svg?raw'
import copy from 'lucide-static/icons/copy.svg?raw'
import cornerDownLeft from 'lucide-static/icons/corner-down-left.svg?raw'
import cpu from 'lucide-static/icons/cpu.svg?raw'
import ellipsis from 'lucide-static/icons/ellipsis.svg?raw'
import externalLink from 'lucide-static/icons/external-link.svg?raw'
import fileCode from 'lucide-static/icons/file-code.svg?raw'
import filePen from 'lucide-static/icons/file-pen.svg?raw'
import fileText from 'lucide-static/icons/file-text.svg?raw'
import flask from 'lucide-static/icons/flask-conical.svg?raw'
import folderOpen from 'lucide-static/icons/folder-open.svg?raw'
import folderPlus from 'lucide-static/icons/folder-plus.svg?raw'
import folderSearch from 'lucide-static/icons/folder-search.svg?raw'
import folder from 'lucide-static/icons/folder.svg?raw'
import gitBranch from 'lucide-static/icons/git-branch.svg?raw'
import globe from 'lucide-static/icons/globe.svg?raw'
import hand from 'lucide-static/icons/hand.svg?raw'
import history from 'lucide-static/icons/history.svg?raw'
import image from 'lucide-static/icons/image.svg?raw'
import inbox from 'lucide-static/icons/inbox.svg?raw'
import key from 'lucide-static/icons/key-round.svg?raw'
import languages from 'lucide-static/icons/languages.svg?raw'
import lock from 'lucide-static/icons/lock-keyhole.svg?raw'
import logIn from 'lucide-static/icons/log-in.svg?raw'
import menu from 'lucide-static/icons/menu.svg?raw'
import messages from 'lucide-static/icons/messages-square.svg?raw'
import minus from 'lucide-static/icons/minus.svg?raw'
import paperclip from 'lucide-static/icons/paperclip.svg?raw'
import pencil from 'lucide-static/icons/pencil.svg?raw'
import play from 'lucide-static/icons/play.svg?raw'
import palette from 'lucide-static/icons/palette.svg?raw'
import plug from 'lucide-static/icons/plug.svg?raw'
import plus from 'lucide-static/icons/plus.svg?raw'
import retry from 'lucide-static/icons/rotate-ccw.svg?raw'
import rocket from 'lucide-static/icons/rocket.svg?raw'
import search from 'lucide-static/icons/search.svg?raw'
import send from 'lucide-static/icons/send.svg?raw'
import settings from 'lucide-static/icons/settings-2.svg?raw'
import shield from 'lucide-static/icons/shield-check.svg?raw'
import smartphone from 'lucide-static/icons/smartphone.svg?raw'
import sparkle from 'lucide-static/icons/sparkle.svg?raw'
import squarePen from 'lucide-static/icons/square-pen.svg?raw'
import squareTerminal from 'lucide-static/icons/square-terminal.svg?raw'
import sunMoon from 'lucide-static/icons/sun-moon.svg?raw'
import trash from 'lucide-static/icons/trash-2.svg?raw'
import trendingUp from 'lucide-static/icons/trending-up.svg?raw'
import user from 'lucide-static/icons/user-round.svg?raw'
import userPlus from 'lucide-static/icons/user-plus.svg?raw'
import users from 'lucide-static/icons/users-round.svg?raw'
import wallet from 'lucide-static/icons/wallet.svg?raw'
import wifiOff from 'lucide-static/icons/wifi-off.svg?raw'
import wifi from 'lucide-static/icons/wifi.svg?raw'
import x from 'lucide-static/icons/x.svg?raw'

/** Drawn at build time: an icon on screen is one ready piece of SVG, not a component per line. */
export const icons = {
  appWindow,
  archive,
  arrowDown,
  arrowRight,
  arrowUp,
  bell,
  bookOpen,
  calendarClock,
  chartColumn,
  check,
  chevronDown,
  chevronLeft,
  chevronRight,
  chevronsUpDown,
  clock,
  copy,
  cornerDownLeft,
  cpu,
  ellipsis,
  externalLink,
  fileCode,
  filePen,
  fileText,
  flask,
  folder,
  folderOpen,
  folderPlus,
  folderSearch,
  gitBranch,
  globe,
  hand,
  history,
  image,
  inbox,
  key,
  languages,
  lock,
  logIn,
  menu,
  messages,
  minus,
  palette,
  paperclip,
  pencil,
  play,
  plug,
  plus,
  retry,
  rocket,
  search,
  send,
  settings,
  shield,
  smartphone,
  sparkle,
  squarePen,
  squareTerminal,
  sunMoon,
  trash,
  trendingUp,
  user,
  userPlus,
  users,
  wallet,
  wifi,
  wifiOff,
  x,
}

export type IconName = keyof typeof icons
