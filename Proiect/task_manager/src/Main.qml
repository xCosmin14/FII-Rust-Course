import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import task_manager

ApplicationWindow {
    id: appWindow

    minimumWidth: 1024; minimumHeight: 768
    visibility: Window.Maximized; visible: true
    title: "Rs-Manager"

    color: Theme.windowBackground

    property int currentTabIndex: 0
    property string defaultTab: "Processes"
    property string updateSpeed: "Medium"
    property bool groupByType: true

    readonly property var tabNames: ["Processes", "Performance", "Startup"]
    readonly property var updateSpeedOptions: ["High", "Medium", "Low", "Paused"]


    Shortcut {
        sequence: "1"
        onActivated: {
            AppState.set_active_tab(0)
            appWindow.currentTabIndex = 0
        }
    }

    Shortcut {
        sequence: "2"
        onActivated: {
            AppState.set_active_tab(1)
            appWindow.currentTabIndex = 1
        }
    }

    Shortcut {
        sequence: "3"
        onActivated: {
            AppState.set_active_tab(2)
            appWindow.currentTabIndex = 2
        }
    }

    Shortcut {
    sequence: "F11"
    onActivated: 
    {
        if (appWindow.visibility === Window.Maximized || appWindow.visibility === Window.FullScreen)
            appWindow.showNormal()
        else appWindow.showMaximized()
        
    }}


    Component.onCompleted: {
        var savedDefault = AppState.default_tab()
        if (savedDefault >= 0 && savedDefault < tabNames.length) {
            currentTabIndex = savedDefault
            defaultTab = tabNames[savedDefault]
        }
        AppState.set_active_tab(currentTabIndex)
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            id: viewPreferencesBar

            Layout.fillWidth: true
            Layout.preferredHeight: 48
            color: Theme.windowBackground

            Rectangle {
                anchors.top: parent.top
                width: parent.width; height: 1
                color: Theme.toolbarBorder
                opacity: 0.5
            }
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width; height: 1
                color: Theme.toolbarBorder
                opacity: 0.5
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Theme.sp4; anchors.rightMargin: Theme.sp4
                spacing: Theme.sp8

                RowLayout {
                    spacing: Theme.sp4

                    Text {
                        text: "Default tab:"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.controlText
                    }
                    PillDropdown {
                        model: appWindow.tabNames
                        currentValue: appWindow.defaultTab
                        onSelected: (val) => {
                            appWindow.defaultTab = val

                            var idx = appWindow.tabNames.indexOf(val)
                            if (idx >= 0) AppState.set_default_tab(idx)
                        }
                    }
                }

                RowLayout {
                    spacing: Theme.sp4
                    Text {
                        text: "Update speed:"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.controlText
                    }
                    PillDropdown {
                        model: appWindow.updateSpeedOptions
                        currentValue: appWindow.updateSpeed
                        onSelected: (val) => appWindow.updateSpeed = val
                    }
                }

                // Group by type
                RowLayout {
                    visible: appWindow.currentTabIndex !== 1

                    spacing: Theme.sp4
                    Text {
                        text: "Group by type"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.controlText
                    }
                    Rectangle {
                        width: 33; height: 32
                        radius: Theme.sp1
                        color: Theme.controlFill
                        border.width: 0.5; border.color: Theme.controlBorder

                        Canvas {
                            visible: appWindow.groupByType
                            anchors.centerIn: parent
                            width: 18; height: 18
                            onPaint: {
                                var ctx = getContext("2d")
                                ctx.clearRect(0, 0, width, height)
                                ctx.strokeStyle = Theme.controlText
                                ctx.lineWidth = 2.2
                                ctx.lineCap = "round"
                                ctx.lineJoin = "round"
                                ctx.beginPath()
                                ctx.moveTo(3, 9.5)
                                ctx.lineTo(7.2, 13.5)
                                ctx.lineTo(15, 4.5)
                                ctx.stroke()
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: appWindow.groupByType = !appWindow.groupByType
                        }
                    }
                }

                Item { Layout.fillWidth: true }
            }
        }

        // =====================================================================
        // 2. Section Tabs Bar (Processes | Performance | Startup)
        // =====================================================================
        Rectangle {
            id: sectionTabsBar
            Layout.fillWidth: true; Layout.preferredHeight: 48
            color: Theme.windowBackground

            Row {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left; anchors.leftMargin: Theme.sp4
                spacing: Theme.sp2

                Repeater {
                    model: appWindow.tabNames
                    delegate: Row {
                        id: tabDelegate
                        required property string modelData
                        required property int index

                        spacing: Theme.sp2
                        height: 32

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: tabDelegate.modelData
                            font.family: Theme.fontSans
                            font.pixelSize: Theme.fsBig
                            font.weight: Font.DemiBold
                            color: appWindow.currentTabIndex === tabDelegate.index
                                   ? Theme.accentHover : Theme.primaryText

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    appWindow.currentTabIndex = tabDelegate.index
                                    AppState.set_active_tab(tabDelegate.index)
                                }
                            }
                        }

                        Rectangle {
                            visible: tabDelegate.index < appWindow.tabNames.length - 1
                            anchors.verticalCenter: parent.verticalCenter
                            width: 1.5; height: 24
                            color: Theme.toolbarBorder
                        }
                    }
                }
            }
        }

        StackLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            currentIndex: appWindow.currentTabIndex

            Loader {
                source: "qrc:/app/components/processes/processes.qml"
                onLoaded: item.groupByType = Qt.binding(() => appWindow.groupByType)
            }
            Loader {
                source: "qrc:/app/components/metrics/metrics.qml"
            }
            Loader {
                source: "qrc:/app/components/startup/startup.qml"
            }
        }
    }

    component PillDropdown: Rectangle { //select-uri
        id: dropdownRoot
        property var model: []
        property string currentValue: ""
        signal selected(string value)

        width: 140; height: 32
        radius: Theme.sp4
        color: Theme.controlFill
        border.width: 0.5; border.color: Theme.controlBorder

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Theme.sp4; anchors.rightMargin: 12
            spacing: 4

            Text {
                Layout.fillWidth: true
                text: dropdownRoot.currentValue
                elide: Text.ElideRight
                font.family: Theme.fontSans
                font.pixelSize: Theme.fsSmall
                font.letterSpacing: 0.48
                color: Theme.controlText
            }

            Canvas {
                width: 14; height: 14
                opacity: Theme.levelDropdownChevron
                onPaint: {
                    var ctx = getContext("2d")
                    ctx.clearRect(0, 0, width, height)
                    ctx.strokeStyle = Theme.controlText
                    ctx.lineWidth = 1.6
                    ctx.lineCap = "round"
                    ctx.lineJoin = "round"
                    ctx.beginPath()
                    ctx.moveTo(3, 5)
                    ctx.lineTo(7, 9.5)
                    ctx.lineTo(11, 5)
                    ctx.stroke()
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: dropdownMenu.open()
        }

        Menu {
            id: dropdownMenu
            y: dropdownRoot.height + 4
            width: dropdownRoot.width

            Repeater {
                model: dropdownRoot.model
                delegate: MenuItem {
                    required property string modelData
                    text: modelData
                    onTriggered: dropdownRoot.selected(modelData)
                }
            }
        }
    }
}