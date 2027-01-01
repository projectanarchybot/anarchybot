// When a routine runs and how it stands, in words (web/src/routines/words.ts and watch.ts).
import Foundation

private let hourMinutes = 60
private let minuteMs: Int64 = 60_000
private let weekDays = 7
private let lastDayOfMonth = 31
private let soonHours = 3
private let workdays = [1, 2, 3, 4, 5]

/// How long a day of a week is written.
public enum DayStyle {
    case full, short, narrow
}

extension Words {
    /// The name of a day of the week, 1 being Monday.
    public func dayName(_ day: Int, _ style: DayStyle = .full) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        let names: [String] =
            switch style {
            case .full: formatter.standaloneWeekdaySymbols
            case .short: formatter.shortStandaloneWeekdaySymbols
            case .narrow: formatter.veryShortStandaloneWeekdaySymbols
            }
        // The system begins the week on Sunday.
        let name = names.indices.contains(day % weekDays) ? names[day % weekDays] : ""
        let plain = name.replacingOccurrences(of: "-feira", with: "")
        return plain.hasSuffix(".") ? String(plain.dropLast()) : plain
    }

    public func listed(_ items: [String]) -> String {
        guard items.count > 1, let last = items.last else { return items.first ?? "" }
        let and = language.hasPrefix("pt") ? " e " : " and "
        return items.dropLast().joined(separator: ", ") + and + last
    }
}

extension PageWords {
    public func interval(_ minutes: Int) -> String {
        minutes % hourMinutes == 0
            ? routinesPage_everyHours(minutes / hourMinutes) : routinesPage_everyMinutes(minutes)
    }
}

public func describeWhen(_ w: any Words, _ pages: any PageWords, _ at: When) -> String {
    if at.kind == "call" { return pages.routinesPage_onCall }
    if at.kind == "every" {
        guard let from = at.from, let to = at.to else { return pages.interval(at.minutes) }
        let hours = pages.routinesPage_between(pages.interval(at.minutes), clock(from), clock(to))
        if at.days.isEmpty { return hours }
        return "\(hours), \(w.listed(at.days.map { w.dayName($0, .short) }))"
    }
    let time = clock(at.at)
    if let day = at.monthDay { return pages.routinesPage_monthly(String(day), time) }
    if at.days.count == weekDays { return pages.routinesPage_everyDay(time) }
    if at.days == workdays { return pages.routinesPage_weekdays(time) }
    if at.days.count == 1, let only = at.days.first {
        return pages.routinesPage_oneDay(w.dayName(only), only > workdays.count, time)
    }
    return pages.routinesPage_someDays(w.sentence(w.listed(at.days.map { w.dayName($0, .short) })), time)
}

/// When it runs, as short as the tag of a card: "Dias úteis, 8:40".
public func briefWhen(_ w: any Words, _ pages: any PageWords, _ at: When) -> String {
    if at.kind != "clock" { return describeWhen(w, pages, at) }
    let style: DayStyle = at.days.count > 2 ? .short : .full
    let on: String
    if at.monthDay == lastDayOfMonth {
        on = pages.routinesPage_lastDay
    } else if let day = at.monthDay {
        on = pages.routinesPage_dayOfMonth(String(day))
    } else if at.days.count == weekDays {
        on = pages.routinesPage_daily
    } else if at.days == workdays {
        on = pages.routinesPage_workdays
    } else {
        on = w.sentence(w.listed(at.days.map { w.dayName($0, style) }))
    }
    return "\(on), \(clock(at.at))"
}

/// "Hoje, 07:00", "Amanhã, 07:00", "Segunda, 09:00", "3 de jan., 09:00".
public func momentSaid(
    _ w: any Words, _ pages: any PageWords, _ at: Int64, now: Date = Date(), calendar: Calendar = .current
) -> String {
    let today = Days.text(now, calendar)
    let day = Days.text(at: at, calendar)
    let said: String
    switch daysBetween(today, day, calendar) {
    case 1: said = pages.things_tomorrow
    case 0: said = pages.things_today
    case -1: said = pages.things_yesterday
    case -(weekDays - 1)...(weekDays - 1): said = w.dayName(Days.weekday(day, calendar))
    default: said = w.shortDay(Days.date(day, calendar) ?? now, calendar: calendar)
    }
    return "\(w.sentence(said)), \(Days.time(at: at, calendar))"
}

/// What the card of a routine says of it, and the colour of what is said.
public struct RoutineStanding: Sendable, Equatable {
    public var said: String
    /// `muted`, or the name of a colour.
    public var tone: String
}

public func standing(
    _ w: any Words, _ pages: any PageWords, _ routine: Routine, now: Date = Date(), calendar: Calendar = .current
) -> RoutineStanding {
    let status = routine.runs.first?.status
    if let off = routine.off {
        let said: String =
            switch off {
            case "agent": pages.routinesPage_offReasons_agent
            case "folder": pages.routinesPage_offReasons_folder
            case "flow": pages.routinesPage_offReasons_flow
            case "retired": pages.routinesPage_offReasons_retired
            case "access": pages.routinesPage_offReasons_access
            default: off
            }
        return RoutineStanding(said: said, tone: "muted")
    }
    let said = status.map { statusSaid(pages, $0) } ?? ""
    if status == "queued" || status == "running" { return RoutineStanding(said: said, tone: "green") }
    if status == "waiting" || status == "paused" { return RoutineStanding(said: said, tone: "orange") }
    if !routine.on { return RoutineStanding(said: pages.routinesPage_paused, tone: "muted") }
    if status == "failed" || status == "limit" { return RoutineStanding(said: said, tone: "red") }
    if status == "stopped" { return RoutineStanding(said: said, tone: "muted") }
    let today = Days.text(now, calendar)
    if let latest = routine.runs.first, Days.text(at: latest.at, calendar) == today {
        return RoutineStanding(
            said: latest.quiet ? pages.routinesPage_quietToday : pages.routinesPage_doneToday, tone: "muted")
    }
    guard let next = routine.next else { return RoutineStanding(said: pages.routinesPage_waiting, tone: "muted") }
    if Days.text(at: next, calendar) != today {
        return RoutineStanding(said: momentSaid(w, pages, next, now: now, calendar: calendar), tone: "muted")
    }
    let minutes = Int((next - Int64(now.timeIntervalSince1970 * 1000) + minuteMs - 1) / minuteMs)
    let soon: String
    if minutes >= soonHours * hourMinutes {
        soon = w.sentence(pages.things_today)
    } else if minutes < hourMinutes {
        soon = pages.routinesPage_inMinutes(max(minutes, 1))
    } else {
        soon = pages.routinesPage_inHours(minutes / hourMinutes)
    }
    return RoutineStanding(said: soon, tone: "muted")
}

public func statusSaid(_ pages: any PageWords, _ status: String) -> String {
    switch status {
    case "queued": pages.routinesPage_status_queued
    case "running": pages.routinesPage_status_running
    case "waiting": pages.routinesPage_status_waiting
    case "paused": pages.routinesPage_status_paused
    case "failed": pages.routinesPage_status_failed
    case "limit": pages.routinesPage_status_limit
    case "stopped": pages.routinesPage_status_stopped
    default: pages.routinesPage_status_done
    }
}

/// What the eyes of the bot of a routine say of its last run.
public func routineState(_ routine: Routine, now: Date = Date(), calendar: Calendar = .current) -> BotState {
    guard let latest = routine.runs.first else { return .resting }
    if latest.status == "running" || latest.status == "queued" { return .working }
    let today = Days.text(at: latest.at, calendar) == Days.text(now, calendar)
    return latest.status == "done" && today ? .done : .resting
}

/// How a watch stands, in the line under its name.
public func watchNote(
    _ w: any Words, _ pages: any PageWords, _ routine: Routine, now: Date = Date(), calendar: Calendar = .current
) -> String {
    guard let watch = routine.watch else { return "" }
    if watch.kind == "news" { return watch.detail ?? briefWhen(w, pages, routine.when) }
    let today = Days.text(now, calendar)
    let looked = routine.state?.looked
    let trouble: String? =
        switch routine.state?.trouble {
        case "refused": pages.watches_troubles_refused
        case "gone": pages.watches_troubles_gone
        case "unanswered": pages.watches_troubles_unanswered
        case "missing": pages.watches_troubles_missing
        default: nil
        }
    if watch.kind == "page" {
        let changed = routine.state?.changed.map { Days.text(at: $0, calendar) == today } == true
        let now = changed ? pages.watches_changedToday : pages.watches_unchanged
        return "\(watch.detail ?? pages.watches_page). \(trouble ?? (looked == nil ? pages.watches_notYet : now))"
    }
    var seen: String?
    if let price = routine.state?.price, let looked {
        let said = w.price(Amount(cents: price.cents, currency: price.currency))
        let day = Days.text(at: looked, calendar)
        let date = Days.date(day, calendar) ?? Date()
        seen = day == today ? pages.watches_today(said) : pages.watches_on(said, w.shortDay(date, calendar: calendar))
    }
    let limit = watch.below.map { pages.watches_below(w.price(Amount(cents: $0.cents, currency: $0.currency))) }
    return [trouble ?? seen ?? pages.watches_notYet, limit].compactMap(\.self).joined(separator: ". ")
}
