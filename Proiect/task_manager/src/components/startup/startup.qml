import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../"

Item {
    id: root
    implicitWidth: Window.width; implicitHeight: 984

    property var startupEntries: [
        {
            name: "Audio Service",
            path: "/usr/bin/pipewire",
            author: "PipeWire Project",
            enabled: true,
            iconKind: "audio",
            iconColor: "#5a3e99",
            iconSource: ""
        },
        {
            name: "Bluetooth Service",
            path: "/usr/lib/bluetooth/bluetoothd",
            author: "BlueZ Project",
            enabled: false,
            iconKind: "audio",
            iconColor: "#5a3e99",
            iconSource: ""
        },
        {
            name: "Clipboard Manager",
            path: "/usr/bin/gpaste-client",
            author: "GPaste Contributors",
            enabled: false,
            iconKind: "folder",
            iconColor: "#b76e22",
            iconSource: ""
        },
        {
            name: "Desktop Keyring",
            path: "/usr/bin/gnome-keyring-daemon",
            author: "GNOME Project",
            enabled: true,
            iconKind: "service",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "Desktop Shell",
            path: "/usr/bin/desktop-shell",
            author: "Desktop Shell Team",
            enabled: true,
            iconKind: "image",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "Network Service",
            path: "/usr/sbin/networkd",
            author: "Network Service Team",
            enabled: true,
            iconKind: "network",
            iconColor: "#1d6f72",
            iconSource: ""
        },
        {
            name: "Notification Service",
            path: "/usr/bin/dunst",
            author: "Dunst Contributors",
            enabled: true,
            iconKind: "network",
            iconColor: "#1d6f72",
            iconSource: ""
        },
        {
            name: "Power Manager",
            path: "/usr/bin/xfce4-power-manager",
            author: "Xfce Project",
            enabled: true,
            iconKind: "image",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "Print Service",
            path: "/usr/sbin/cupsd",
            author: "OpenPrinting",
            enabled: false,
            iconKind: "service",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "System Journal",
            path: "/usr/lib/systemd/systemd-journald",
            author: "systemd Contributors",
            enabled: true,
            iconKind: "service",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "Update Service",
            path: "/usr/lib/packagekitd",
            author: "PackageKit Project",
            enabled: true,
            iconKind: "service",
            iconColor: "#394867",
            iconSource: ""
        },
        {
            name: "Volume Control",
            path: "/usr/bin/pasystray",
            author: "pasystray Contributors",
            enabled: false,
            iconKind: "audio",
            iconColor: "#5a3e99",
            iconSource: ""
        }
    ]

    signal toggleStartupEnabledRequested(int index, string executablePath, bool enabled)
    signal openFileLocationRequested(string executablePath)
    signal searchOnlineRequested(string appName)
    signal propertiesRequested(string executablePath)

    function toggleEntryStatus(entryIndex) {
        var copy = JSON.parse(JSON.stringify(startupEntries))
        var nextState = !copy[entryIndex].enabled
        copy[entryIndex].enabled = nextState
        startupEntries = copy
        root.toggleStartupEnabledRequested(entryIndex, copy[entryIndex].path, nextState)
    }

    // Meniu click-dreapta pe intrare
    property var contextEntry: null
    property int contextIndex: -1
    Menu {
        id: startupContextMenu
        MenuItem {
            text: (root.contextEntry && root.contextEntry.enabled) ? "Disable" : "Enable"
            onTriggered: if (root.contextIndex >= 0) root.toggleEntryStatus(root.contextIndex)
        }
        MenuSeparator {}
        MenuItem {
            text: "Open file location"
            onTriggered: if (root.contextEntry) root.openFileLocationRequested(root.contextEntry.path)
        }
        MenuItem {
            text: "Search online"
            onTriggered: if (root.contextEntry) root.searchOnlineRequested(root.contextEntry.name)
        }
        MenuItem {
            text: "Properties"
            onTriggered: if (root.contextEntry) root.propertiesRequested(root.contextEntry.path)
        }
    }

    // =========================================================================
    // 2. CARDUL PRINCIPAL ("Startup items")
    // =========================================================================
    Rectangle {
        id: startupItemsCard
        anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right
        anchors.topMargin: Theme.sp4; anchors.leftMargin: Theme.sp8; anchors.rightMargin: Theme.sp8
        height: Math.min(parent.height - Theme.sp4 - 21, cardLayout.implicitHeight)
        radius: 16
        color: Theme.surfaceBackground
        border.width: 1; border.color: Theme.cardBorder
        clip: true

        ColumnLayout {
            id: cardLayout
            anchors.fill: parent
            spacing: 0

            // -----------------------------------------------------------------
            // A. Antetul tabelului ("Column headers", height: 60)
            // -----------------------------------------------------------------
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 48
                color: Theme.tableHeaderBg

                RowLayout {
                    anchors.fill: parent; 
                    anchors.leftMargin: Theme.sp8; anchors.rightMargin: Theme.sp8; anchors.topMargin: -8;
                    spacing: Theme.sp4

                    // Slot iconiță (24px)
                    Item { Layout.preferredWidth: 24; Layout.fillHeight: true }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 387
                        text: "Name"
                        font.family: Theme.fontSans; font.pixelSize: Theme.fsBase; font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 723
                        text: "Executable path"
                        font.family: Theme.fontSans; font.pixelSize: Theme.fsBase; font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 401
                        text: "Author"
                        font.family: Theme.fontSans; font.pixelSize: Theme.fsBase; font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 193
                        text: "Status"
                        font.family: Theme.fontSans; font.pixelSize: Theme.fsBase; font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }
                }
            }

            // -----------------------------------------------------------------
            // B. Lista intrărilor de startup ("Startup entries")
            // -----------------------------------------------------------------
            Flickable {
                id: startupFlickable
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredHeight: entriesColumn.implicitHeight
                contentWidth: width; contentHeight: entriesColumn.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                }

                Column {
                    id: entriesColumn
                    width: startupFlickable.width
                    spacing: 0

                    Repeater {
                        model: root.startupEntries
                        delegate: StartupRow {
                            required property var modelData
                            required property int index

                            width: entriesColumn.width
                            entryItem: modelData
                            rowIndex: index
                            onToggleStatus: root.toggleEntryStatus(index)
                            onRightClicked: (item) => {
                                root.contextEntry = item
                                root.contextIndex = index
                                startupContextMenu.popup()
                            }
                        }
                    }
                }
            }

            // -----------------------------------------------------------------
            // C. Footer ("12 entries shown", height: 48)
            // -----------------------------------------------------------------
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 48
                color: Theme.surfaceBackground

                Rectangle {
                    anchors.top: parent.top; width: parent.width; height: 1
                    color: Theme.rowDivider
                }

                Text {
                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; anchors.leftMargin: 24
                    text: root.startupEntries.length + " entries shown"
                    font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.Medium
                    color: Theme.primaryText
                }
            }
        }
    }

    // =========================================================================
    // 3. COMPONENTE INTERNE REUTILIZABILE
    // =========================================================================
    component StartupRow: Rectangle {
        id: rowRoot
        property var entryItem
        property int rowIndex: 0

        signal toggleStatus()
        signal rightClicked(var item)

        height: 44
        color: {
            if (rowHover.containsMouse) return Theme.expandedRowBg
            return (rowIndex % 2 === 1) ? Theme.zebraRowBg : "transparent"
        }

        Rectangle {
            anchors.top: parent.top; width: parent.width; height: 1
            color: Theme.rowDivider
        }

        MouseArea {
            id: rowHover
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: (mouse) => {
                if (mouse.button === Qt.RightButton) {
                    rowRoot.rightClicked(rowRoot.entryItem)
                }
            }
        }

        RowLayout {
            anchors.fill: parent; anchors.leftMargin: Theme.sp8; anchors.rightMargin: Theme.sp8
            spacing: Theme.sp4

            // Coloana 1: Iconița aplicației (24x24)
            AppIconBadge {
                Layout.preferredWidth: 24; Layout.preferredHeight: 24
                iconSource: rowRoot.entryItem.iconSource
                iconKind: rowRoot.entryItem.iconKind
                badgeColor: rowRoot.entryItem.iconColor
            }

            // Coloana 2: Name
            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 387
                text: rowRoot.entryItem.name
                elide: Text.ElideRight
                font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.DemiBold
                color: Theme.primaryText
            }

            // Coloana 3: Executable path
            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 723
                text: rowRoot.entryItem.path
                elide: Text.ElideMiddle
                opacity: Theme.levelPathText
                font.family: Theme.fontMono; font.pixelSize: 14; font.weight: Font.Normal
                color: Theme.primaryText
            }

            // Coloana 4: Author
            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 401
                text: rowRoot.entryItem.author
                elide: Text.ElideRight
                font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.Normal
                color: Theme.primaryText
            }

            // Coloana 5: Status pill ("Enabled" / "Disabled")
            Item {
                Layout.fillWidth: true; Layout.preferredWidth: 193; Layout.fillHeight: true

                Rectangle {
                    id: statusPill
                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
                    width: statusRow.implicitWidth + Theme.sp4; height: 27
                    radius: 16
                    color: rowRoot.entryItem.enabled
                           ? Qt.rgba(98 / 255, 46 / 255, 255 / 255, 0.10)
                           : (Theme.isDark
                              ? Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.08)
                              : Qt.rgba(26 / 255, 26 / 255, 26 / 255, 0.06))

                    Row {
                        id: statusRow
                        anchors.centerIn: parent
                        spacing: Theme.sp2

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 6; height: 6
                            radius: 3
                            color: rowRoot.entryItem.enabled ? Theme.accentHover : Theme.primaryText
                            opacity: rowRoot.entryItem.enabled ? 1.0 : 0.46
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: rowRoot.entryItem.enabled ? "Enabled" : "Disabled"
                            font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.Medium
                            color: Theme.primaryText
                            opacity: rowRoot.entryItem.enabled ? 1.0 : 0.74
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: rowRoot.toggleStatus()
                    }
                }
            }
        }
    }

    component AppIconBadge: Rectangle {
        id: badge
        property string iconSource: ""
        property string iconKind: "service"
        property color badgeColor: "#394867"

        width: 24; height: 24
        radius: 5
        color: badgeColor
        clip: true

        Image {
            id: realIcon
            anchors.fill: parent
            source: badge.iconSource
            visible: status === Image.Ready
            fillMode: Image.PreserveAspectFit
            smooth: true
        }

        Text {
            visible: !realIcon.visible
            anchors.centerIn: parent
            color: "#ffffff"
            font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.Bold
            text: {
                switch (badge.iconKind) {
                case "browser":  return "🌐"
                case "code":     return "<>"
                case "folder":   return "📁"
                case "terminal": return ">_"
                case "music":    return "♪"
                case "image":    return "▣"
                case "network":  return "◈"
                case "audio":    return "ılı"
                default:         return "⚙"
                }
            }
        }
    }
}