import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A rounded toggle for filters and the view switch: filled while `active`.
// `count` trails the label in a quieter colour.
QQC2.AbstractButton {
    id: chip

    property bool active: false
    property string count

    leftPadding: Kirigami.Units.mediumSpacing
    rightPadding: Kirigami.Units.mediumSpacing
    topPadding: Kirigami.Units.smallSpacing
    bottomPadding: Kirigami.Units.smallSpacing
    Accessible.role: Accessible.CheckBox
    Accessible.name: text
    Accessible.checkable: true
    Accessible.checked: active

    background: UqPick {
        radius: height / 2
        rest: Theme.surface
        selected: chip.active
        hovered: chip.hovered
        focused: chip.visualFocus
        // The chip's outline while it is neither on nor pointed at.
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: "transparent"
            border.color: Theme.border
            border.width: 1
            visible: !chip.active && !chip.hovered && !chip.visualFocus
        }
    }
    contentItem: Row {
        spacing: Kirigami.Units.smallSpacing
        QQC2.Label {
            textFormat: Text.PlainText
            text: chip.text
            color: chip.active ? Theme.accentText : Theme.text
            font.pointSize: Theme.smallSize
        }
        QQC2.Label {
            visible: chip.count !== ""
            textFormat: Text.PlainText
            text: chip.count
            color: chip.active ? Theme.accentText : Theme.textMuted
            font.pointSize: Theme.smallSize
        }
    }
}
