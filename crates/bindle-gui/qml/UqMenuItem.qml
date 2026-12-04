import QtQuick
import QtQuick.Controls

// A menu or drop-down entry that marks a choice as uQ does (UqPick): the entry under the pointer
// or the keyboard is seen through; the one in effect (`current`, or a checked entry) is solid.
MenuItem {
    id: item
    property bool current: checkable && checked

    implicitHeight: 30
    leftPadding: 12
    rightPadding: 12
    indicator: null
    arrow: null
    background: UqPick {
        selected: item.current
        hovered: item.highlighted
        usable: item.enabled
    }
    contentItem: Row {
        spacing: 8
        opacity: item.enabled ? 1 : 0.45
        Label {
            width: parent.width - (more.visible ? more.width + parent.spacing : 0)
            height: parent.height
            text: item.text
            color: item.current ? Theme.selectText : Theme.text
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        Label {
            id: more
            visible: !!item.subMenu
            height: parent.height
            text: "›"
            color: item.current ? Theme.selectText : Theme.textMuted
            verticalAlignment: Text.AlignVCenter
        }
    }
}
