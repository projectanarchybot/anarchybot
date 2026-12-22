import arrowDown from 'lucide-static/icons/arrow-down.svg?raw'
import arrowUp from 'lucide-static/icons/arrow-up.svg?raw'
import check from 'lucide-static/icons/check.svg?raw'
import chevronDown from 'lucide-static/icons/chevron-down.svg?raw'
import chevronLeft from 'lucide-static/icons/chevron-left.svg?raw'
import chevronsUpDown from 'lucide-static/icons/chevrons-up-down.svg?raw'
import cornerDownLeft from 'lucide-static/icons/corner-down-left.svg?raw'
import fileCode from 'lucide-static/icons/file-code.svg?raw'
import fileText from 'lucide-static/icons/file-text.svg?raw'
import folder from 'lucide-static/icons/folder.svg?raw'
import gitBranch from 'lucide-static/icons/git-branch.svg?raw'
import hand from 'lucide-static/icons/hand.svg?raw'
import image from 'lucide-static/icons/image.svg?raw'
import inbox from 'lucide-static/icons/inbox.svg?raw'
import logIn from 'lucide-static/icons/log-in.svg?raw'
import messages from 'lucide-static/icons/messages-square.svg?raw'
import paperclip from 'lucide-static/icons/paperclip.svg?raw'
import play from 'lucide-static/icons/play.svg?raw'
import plus from 'lucide-static/icons/plus.svg?raw'
import retry from 'lucide-static/icons/rotate-ccw.svg?raw'
import settings from 'lucide-static/icons/settings-2.svg?raw'
import squarePen from 'lucide-static/icons/square-pen.svg?raw'
import trendingUp from 'lucide-static/icons/trending-up.svg?raw'
import userPlus from 'lucide-static/icons/user-plus.svg?raw'
import users from 'lucide-static/icons/users-round.svg?raw'
import wifi from 'lucide-static/icons/wifi.svg?raw'
import wifiOff from 'lucide-static/icons/wifi-off.svg?raw'
import x from 'lucide-static/icons/x.svg?raw'

/** Drawn at build time: an icon on screen is one ready piece of SVG, not a component per line. */
export const icons = {
  arrowDown,
  arrowUp,
  check,
  chevronDown,
  chevronLeft,
  chevronsUpDown,
  cornerDownLeft,
  fileCode,
  fileText,
  folder,
  gitBranch,
  hand,
  image,
  inbox,
  logIn,
  messages,
  paperclip,
  play,
  plus,
  retry,
  settings,
  squarePen,
  trendingUp,
  userPlus,
  users,
  wifi,
  wifiOff,
  x,
}

export type IconName = keyof typeof icons
