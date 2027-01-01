// A day a form brought, `YYYY-MM-DD`, said as people say it.
import Foundation

extension PageWords {
    /// `arrived` is when the form came: a day of that month goes without the month.
    public func dayOfForm(
        _ value: String, arrived: Int64, _ words: any Words, _ calendar: Calendar = .current
    ) -> String {
        guard let day = Days.date(value, calendar) else { return value }
        let format = DateFormatter()
        format.calendar = Days.calendar(calendar)
        format.timeZone = format.calendar.timeZone
        format.locale = words.locale
        let said = { (pattern: String) -> String in
            format.dateFormat = pattern
            return format.string(from: day)
        }
        let near = value.prefix(7) == Days.text(at: arrived, calendar).prefix(7)
        return flowForm_onDay(said("EEEE"), said("d"), said("MMMM"), near)
    }
}
