import alarmClock from 'lucide-static/icons/alarm-clock.svg?raw'
import appWindow from 'lucide-static/icons/app-window.svg?raw'
import arrowDown from 'lucide-static/icons/arrow-down.svg?raw'
import arrowUp from 'lucide-static/icons/arrow-up.svg?raw'
import bookHeart from 'lucide-static/icons/book-heart.svg?raw'
import bookOpen from 'lucide-static/icons/book-open.svg?raw'
import calendar from 'lucide-static/icons/calendar.svg?raw'
import calendarClock from 'lucide-static/icons/calendar-clock.svg?raw'
import mail from 'lucide-static/icons/mail.svg?raw'
import chartColumn from 'lucide-static/icons/chart-column.svg?raw'
import check from 'lucide-static/icons/check.svg?raw'
import chevronDown from 'lucide-static/icons/chevron-down.svg?raw'
import chevronLeft from 'lucide-static/icons/chevron-left.svg?raw'
import chevronsUpDown from 'lucide-static/icons/chevrons-up-down.svg?raw'
import clock from 'lucide-static/icons/clock.svg?raw'
import cornerDownLeft from 'lucide-static/icons/corner-down-left.svg?raw'
import ellipsis from 'lucide-static/icons/ellipsis.svg?raw'
import fileCode from 'lucide-static/icons/file-code.svg?raw'
import folder from 'lucide-static/icons/folder.svg?raw'
import folderPlus from 'lucide-static/icons/folder-plus.svg?raw'
import gitBranch from 'lucide-static/icons/git-branch.svg?raw'
import globe from 'lucide-static/icons/globe.svg?raw'
import hand from 'lucide-static/icons/hand.svg?raw'
import house from 'lucide-static/icons/house.svg?raw'
import heartPulse from 'lucide-static/icons/heart-pulse.svg?raw'
import image from 'lucide-static/icons/image.svg?raw'
import inbox from 'lucide-static/icons/inbox.svg?raw'
import key from 'lucide-static/icons/key-round.svg?raw'
import layoutGrid from 'lucide-static/icons/layout-grid.svg?raw'
import listChecks from 'lucide-static/icons/list-checks.svg?raw'
import logIn from 'lucide-static/icons/log-in.svg?raw'
import menu from 'lucide-static/icons/menu.svg?raw'
import messageCircle from 'lucide-static/icons/message-circle.svg?raw'
import messages from 'lucide-static/icons/messages-square.svg?raw'
import paperclip from 'lucide-static/icons/paperclip.svg?raw'
import pencil from 'lucide-static/icons/pencil.svg?raw'
import play from 'lucide-static/icons/play.svg?raw'
import plug from 'lucide-static/icons/plug.svg?raw'
import plus from 'lucide-static/icons/plus.svg?raw'
import retry from 'lucide-static/icons/rotate-ccw.svg?raw'
import search from 'lucide-static/icons/search.svg?raw'
import send from 'lucide-static/icons/send.svg?raw'
import settings from 'lucide-static/icons/settings-2.svg?raw'
import shield from 'lucide-static/icons/shield-check.svg?raw'
import sparkle from 'lucide-static/icons/sparkle.svg?raw'
import squareKanban from 'lucide-static/icons/square-kanban.svg?raw'
import squarePen from 'lucide-static/icons/square-pen.svg?raw'
import squareTerminal from 'lucide-static/icons/square-terminal.svg?raw'
import trash from 'lucide-static/icons/trash-2.svg?raw'
import trendingUp from 'lucide-static/icons/trending-up.svg?raw'
import userPlus from 'lucide-static/icons/user-plus.svg?raw'
import users from 'lucide-static/icons/users-round.svg?raw'
import wallet from 'lucide-static/icons/wallet.svg?raw'
import waypoints from 'lucide-static/icons/waypoints.svg?raw'
import wifi from 'lucide-static/icons/wifi.svg?raw'
import wifiOff from 'lucide-static/icons/wifi-off.svg?raw'
import x from 'lucide-static/icons/x.svg?raw'
import zap from 'lucide-static/icons/zap.svg?raw'

/** Drawn at build time: an icon on screen is one ready piece of SVG, not a component per line. */
export const icons = {
  alarmClock,
  appWindow,
  arrowDown,
  arrowUp,
  bookHeart,
  bookOpen,
  calendar,
  calendarClock,
  mail,
  chartColumn,
  check,
  chevronDown,
  chevronLeft,
  chevronsUpDown,
  clock,
  cornerDownLeft,
  ellipsis,
  fileCode,
  folder,
  folderPlus,
  gitBranch,
  globe,
  hand,
  heartPulse,
  house,
  image,
  inbox,
  key,
  layoutGrid,
  listChecks,
  logIn,
  menu,
  messageCircle,
  messages,
  paperclip,
  pencil,
  play,
  plug,
  plus,
  retry,
  search,
  send,
  settings,
  shield,
  sparkle,
  squareKanban,
  squarePen,
  squareTerminal,
  trash,
  trendingUp,
  userPlus,
  users,
  wallet,
  waypoints,
  wifi,
  wifiOff,
  x,
  zap,
}

export type IconName = keyof typeof icons

/** One of them, or a drawing that only parts loaded later use, as those in `moreIcons.ts`. */
export type IconSource = IconName | { svg: string }
