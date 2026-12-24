import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import task_manager

import "../../"

Item {
    id: root
    implicitWidth: Window.width + Theme.sp32
    implicitHeight: 984 

    property bool groupByType: AppState.settings.group_by_type
    property int refreshIntervalMs: Processes.refresh_speed_ms()

    property var processGroups: []
    property var processMeta: ({}) 
    property int visibleEntriesCount: 0

    property string sortColumn: "processName"
    property bool sortDescending: false

    property real totalCpu: 0
    property real totalRamMb: 0
    property real totalNetMbps: 0


    property var summaryMetrics: [
        { key: "cpu",     label: "CPU %", color: Theme.cpuColor },
        { key: "ram",     label: Window.width > 1460 ? "RAM (GB)" : "RAM", color: Theme.ramColor },
        { key: "network", label: Window.width > 1460 ? "Network (Mb/s)" : "Network", color: Theme.networkColor }
    ]

    signal endTaskRequested(int pid)
    onEndTaskRequested: (pid) => {
        Processes.kill_process(pid)
        root.applyProcessesJson(Processes.refresh_processes(), false)
    }

    signal openFileLocationRequested(int pid)
    onOpenFileLocationRequested: (pid) => Processes.open_process_location(pid)

    signal searchOnlineRequested(int pid)
    onSearchOnlineRequested: (pid) => Processes.search_online(pid)

    signal propertiesRequested(string executablePath)


    // Listă grupată sau plată în funcție de checkbox-ul "Group by type"
    readonly property var effectiveGroups: {
        if (groupByType) return processGroups
        var flat = []
        for (var g = 0; g < processGroups.length; g++) {
            for (var p = 0; p < processGroups[g].processes.length; p++) 
                flat.push(processGroups[g].processes[p])
        }
        return [{ title: "", processes: flat }]
    }

    function buildRowMetrics(proc) {
        return [
            { value: proc.cpu, ratio: proc.cpuRatio, color: Theme.cpuColor },
            { value: proc.ram, ratio: proc.ramRatio, color: Theme.ramColor },
            { value: proc.net, ratio: proc.netRatio, color: Theme.networkColor }
        ]
    }


    function applyProcessesJson(jsonStr, isAutoRefresh) {
        if (!jsonStr) return

        var resp
        try {
            resp = JSON.parse(jsonStr)
        } catch (e) {
            console.warn("Invalid processes JSON:", e)
            return
        }

        if (isAutoRefresh && resp.paused) return

        if (resp.totalCpu !== undefined) root.totalCpu = resp.totalCpu
        if (resp.totalRamMb !== undefined) root.totalRamMb = resp.totalRamMb
        if (resp.totalNetMbps !== undefined) root.totalNetMbps = resp.totalNetMbps

        var meta = root.processMeta

        if (resp.removed) {
            for (var i = 0; i < resp.removed.length; i++)
                delete meta[resp.removed[i]]
        }

        if (resp.added) 
            for (var j = 0; j < resp.added.length; j++) {
                var base = resp.added[j]
                meta[base.pid] = base
            }
        
        var rows = resp.rows || []
        var appsCount = 0, bgCount = 0

        for (var k = 0; k < rows.length; k++) {
            var r = rows[k]
            var info = meta[r.pid] || {}
            var group = r.group || "Background processes"

            if (group === "Apps") appsCount++
            else bgCount++

            var item = {
                pid: r.pid,
                depth: r.depth, childCount: r.childCount,
                isExpanded: r.isExpanded, group: group,

                appName: info.appName || info.processName || ("PID " + r.pid),
                processName: info.processName || "",
                description: info.description || "",
                path: info.path || "",
                iconSource: info.iconSource || "",
                iconKind: "service", 
                iconColor: info.iconSource !== "" ? "transparent" : "#394867",

                cpu: (r.cpu || 0).toFixed(1) + "%", cpuRatio: r.cpuRatio || 0,
                ram: (r.ramMb || 0).toFixed(2), ramRatio: r.ramRatio || 0,
                net: (r.netMbps || 0).toFixed(0), netRatio: r.netRatio || 0
            }

            if (k < processesModel.count) processesModel.set(k, item)
            else processesModel.append(item)
        }

        if (processesModel.count > rows.length)
            processesModel.remove(rows.length, processesModel.count - rows.length)

        root.appsCount = appsCount
        root.backgroundCount = bgCount
        root.visibleEntriesCount = rows.length
    }


    function requestSort(columnKey) {
        if (root.sortColumn === columnKey) root.sortDescending = !root.sortDescending
        else {
            root.sortColumn = columnKey
            root.sortDescending = (columnKey === "cpu" || columnKey === "ram" || columnKey === "network")
        }
        root.applyProcessesJson(Processes.sort_by(columnKey), false)
    }


    ListModel {
        id: processesModel
    }

    property int appsCount: 0
    property int backgroundCount: 0


    Timer {
        interval: root.refreshIntervalMs
        running: root.refreshIntervalMs > 0 && root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: root.applyProcessesJson(Processes.refresh_processes(), true)
    }


    property var contextProcess: null
    Menu {
        id: processContextMenu

        MenuItem {
            text: "End task"
            onTriggered: if (root.contextProcess) root.endTaskRequested(root.contextProcess.pid)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
                acceptedButtons: Qt.NoButton
            }
        }
        MenuSeparator {}
        MenuItem {
            text: "Open file location"
            onTriggered: if (root.contextProcess) root.openFileLocationRequested(root.contextProcess.pid)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
                acceptedButtons: Qt.NoButton
            }
        }
        MenuItem {
            text: "Search online"
            onTriggered: if (root.contextProcess) root.searchOnlineRequested(root.contextProcess.pid)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
                acceptedButtons: Qt.NoButton
            }
        }
        MenuItem {
            text: "Properties"
            onTriggered: if (root.contextProcess) root.propertiesRequested(root.contextProcess.path)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
            }
        }
    }

    Rectangle {
        id: processMonitorCard
        anchors.fill: parent
        anchors.topMargin: Theme.sp4; anchors.leftMargin: Theme.sp8
        anchors.rightMargin: Theme.sp8; anchors.bottomMargin: 21
        radius: Theme.sp4
        color: Theme.surfaceBackground
        border.width: 1; border.color: Theme.cardBorder
        clip: true

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // Antetul tabelului 
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 56
                color: Theme.tableHeaderBg

                RowLayout {
                    anchors.fill: parent
                    anchors.topMargin: -4
                    anchors.leftMargin: Theme.sp4; anchors.rightMargin: Theme.sp4
                    spacing: Theme.sp4

                    Item { Layout.preferredWidth: 40; Layout.fillHeight: true }
                    Item { Layout.preferredWidth: 24; Layout.fillHeight: true }

                    SortableHeader {
                        Layout.fillWidth: true; Layout.preferredWidth: 142
                        label: "App name"
                        columnKey: "name"
                    }

                    SortableHeader {
                        Layout.fillWidth: true; Layout.preferredWidth: 255
                        label: "Path"
                        columnKey: "path"
                    }

                    SortableHeader {
                        Layout.fillWidth: true; Layout.preferredWidth: 143
                        label: "Process name"
                        columnKey: "processName"
                    }

                    SortableHeader {
                        Layout.fillWidth: true; Layout.preferredWidth: 158
                        label: "Description"
                        columnKey: "description"
                    }

                Repeater {
                    model: root.summaryMetrics
                    delegate: Item {
                        id: metricHdr
                        required property var modelData
                        required property int index

                        readonly property string metricTotal: index === 0 ? root.totalCpu.toFixed(1) + "%"
                            : (index === 1 ? ((root.totalRamMb) / 1024.0).toFixed(2).toString()
                                : root.totalNetMbps.toFixed(2))

                        Layout.fillWidth: true; Layout.fillHeight: true
                        Layout.preferredWidth: index === 0 ? 81 : (index === 1 ? 94 : 97)

                        Rectangle {
                            anchors.fill: parent
                            anchors.topMargin: 8; anchors.bottomMargin: 4
                            radius: Theme.sp2
                            color: Theme.expandedRowBg
                            visible: metricMouse.containsMouse
                        }

                        Column {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2

                            Text {
                                anchors.right: parent.right
                                text: metricHdr.metricTotal
                                font.family: Theme.fontSans
                                font.pixelSize: Theme.fsMetricTotal
                                font.weight: Font.DemiBold
                                color: Theme.primaryText
                            }

                            Row {
                                anchors.right: parent.right
                                spacing: 6

                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 6; height: 6
                                    radius: 3
                                    color: metricHdr.modelData.color
                                }

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: metricHdr.modelData.label
                                    font.family: Theme.fontSans
                                    font.pixelSize: Theme.fsSmall
                                    font.weight: Font.Medium
                                    color: Theme.primaryText
                                }

                                SortArrows {
                                    anchors.verticalCenter: parent.verticalCenter
                                    active: root.sortColumn === metricHdr.modelData.key
                                    descending: root.sortDescending
                                }
                            }
                        }

                        MouseArea {
                            id: metricMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.requestSort(metricHdr.modelData.key)
                        }
                    }
                }
                }
            }

            // Corpul tabelului
            ListView {
                id: tableListView
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true; reuseItems: true
                boundsBehavior: Flickable.StopAtBounds
                spacing: 0
                cacheBuffer: 440

                model: processesModel

                section.property: root.groupByType ? "group" : ""
                section.criteria: ViewSection.FullString
                section.labelPositioning: ViewSection.InlineLabels | ViewSection.CurrentLabelAtStart
                section.delegate: Rectangle {
                    id: sectionRoot
                    required property string section

                    width: ListView.view ? ListView.view.width : 0
                    height: 36
                    color: Theme.groupHeaderBg

                    Rectangle {
                        anchors.top: parent.top
                        width: parent.width; height: 1
                        color: Theme.rowDivider
                    }

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left; anchors.leftMargin: 24
                        spacing: 12

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: sectionRoot.section
                            font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.DemiBold
                            color: Theme.primaryText
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: sectionRoot.section === "Apps" ? root.appsCount : root.backgroundCount
                            font.family: Theme.fontSans; font.pixelSize: 14; font.weight: Font.Normal
                            color: Theme.primaryText
                        }
                    }
                }

                delegate: ProcessRow {
                    required property var model
                    required property int index

                    width: ListView.view ? ListView.view.width : 0
                    pid: model.pid
                    depth: model.depth; isChild: model.depth > 0
                    hasChildren: model.childCount > 0; isExpanded: model.isExpanded
                    rowIndex: index

                    appName: model.appName
                    path: model.path
                    processName: model.processName
                    description: model.description
                    iconSource: model.iconSource
                    iconKind: model.iconKind
                    iconColor: iconKind == "service" ? model.iconColor : "transparent"

                    cpuText: model.cpu; cpuRatio: model.cpuRatio
                    ramText: model.ram; ramRatio: model.ramRatio
                    netText: model.net; netRatio: model.netRatio

                    onToggleExpand: root.applyProcessesJson(Processes.toggle_expand(pid), false)
                    onRightClicked: (item) => {
                        root.contextProcess = item
                        processContextMenu.popup()
                    }
                }

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                }
            }

            // C. Footer
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 48
                radius: Theme.sp4
                color: Theme.surfaceBackground

                Rectangle {
                    anchors.top: parent.top
                    width: parent.width; height: 1
                    color: Theme.rowDivider
                }

                Text {
                    anchors.left: parent.left; anchors.leftMargin: 24
                    anchors.top: parent.top; anchors.topMargin: Theme.sp4
                    text: root.visibleEntriesCount + " entries shown"
                    font.family: Theme.fontSans
                    font.pixelSize: Theme.fsSmall
                    font.weight: Font.Medium
                    color: Theme.primaryText
                }
            }
        }
    }


    // 3. COMPONENTE INTERNE REUTILIZABILE

    component SortArrows: Canvas {
        id: arrows
        property bool active: false
        property bool descending: false

        width: 10; height: 14

        onActiveChanged: requestPaint()
        onDescendingChanged: requestPaint()

        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            ctx.lineWidth = 1.5
            ctx.lineCap = "round"
            ctx.lineJoin = "round"

            // Săgeată sus (ascendent)
            ctx.beginPath()
            ctx.strokeStyle = (arrows.active && !arrows.descending) ? Theme.accentHover : Theme.primaryText
            ctx.globalAlpha = (arrows.active && !arrows.descending) ? 1.0 : 0.25
            ctx.moveTo(2, 5.2)
            ctx.lineTo(5, 2.2)
            ctx.lineTo(8, 5.2)
            ctx.stroke()

            // Săgeată jos (descendent)
            ctx.beginPath()
            ctx.strokeStyle = (arrows.active && arrows.descending) ? Theme.accentHover : Theme.primaryText
            ctx.globalAlpha = (arrows.active && arrows.descending) ? 1.0 : 0.25
            ctx.moveTo(2, 8.8)
            ctx.lineTo(5, 11.8)
            ctx.lineTo(8, 8.8)
            ctx.stroke()

            ctx.globalAlpha = 1.0
        }
    }

    component SortableHeader: Item {
        id: hdr
        property string label: ""
        property string columnKey: ""
        readonly property bool isActive: root.sortColumn === hdr.columnKey

        Layout.fillHeight: true

        Rectangle {
            anchors.fill: parent
            anchors.topMargin: 8; anchors.bottomMargin: 4
            radius: Theme.sp2
            color: Theme.expandedRowBg
            visible: hdrMouse.containsMouse
        }

        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6

            Text {
                width: Math.min(implicitWidth, Math.max(0, hdr.width - 18))
                anchors.verticalCenter: parent.verticalCenter
                text: hdr.label
                elide: Text.ElideRight
                font.family: Theme.fontSans
                font.pixelSize: Theme.fsBase
                font.weight: Font.DemiBold
                color: Theme.primaryText
            }

            SortArrows {
                anchors.verticalCenter: parent.verticalCenter
                active: hdr.isActive
                descending: root.sortDescending
            }
        }

        MouseArea {
            id: hdrMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.requestSort(hdr.columnKey)
        }
    }

    component ProcessRow: Rectangle {
        id: rowRoot
        property int pid: 0
        property int depth: 0; property bool isExpanded: false
        property bool isChild: false; property bool hasChildren: false
        property bool hasBar: Window.width >= 1460
        property int rowIndex: 0

        property string appName: ""
        property string path: ""
        property string processName: ""
        property string description: ""
        property string iconSource: ""
        property string iconKind: "service"
        property color iconColor: "#394867"

        property string cpuText: ""
        property real cpuRatio: 0
        property string ramText: ""
        property real ramRatio: 0
        property string netText: ""
        property real netRatio: 0

        signal toggleExpand()
        signal rightClicked(var item)

        height: 44
        color: {
            if (rowHover.containsMouse) return Theme.expandedRowBg
            if (isChild) return Theme.childRowBg
            if (hasChildren && isExpanded) return Theme.expandedRowBg
            return (rowIndex % 2 === 1) ? Theme.zebraRowBg : "transparent"
        }

        Rectangle {
            anchors.top: parent.top
            width: parent.width; height: 1
            color: Theme.rowDivider
        }

        MouseArea {
            id: rowHover
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: (mouse) => {
                if (mouse.button === Qt.RightButton) {
                    rowRoot.rightClicked({
                        pid: rowRoot.pid,
                        path: rowRoot.path,
                        appName: rowRoot.appName
                    })
                }
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Theme.sp4; anchors.rightMargin: Theme.sp4
            spacing: Theme.sp4

            Item {
                Layout.preferredWidth: Theme.sp8; Layout.fillHeight: true
                Layout.leftMargin: rowRoot.depth > 1 ? (rowRoot.depth - 1) * 16 : 0

                Item {
                    visible: rowRoot.isChild
                    anchors.fill: parent

                    Rectangle {
                        x: 19; y: 0
                        width: 1; height: parent.height
                        color: Theme.accentHover
                        opacity: Theme.levelTreeGuide
                    }
                    Rectangle {
                        x: 19; y: 21
                        width: 11; height: 1
                        color: Theme.accentHover
                        opacity: Theme.levelTreeGuide
                    }
                }

                Rectangle {
                    visible: rowRoot.hasChildren
                    anchors.centerIn: parent
                    width: Theme.sp8; height: Theme.sp8
                    radius: Theme.sp2
                    color: rowRoot.isExpanded ? Theme.chevronExpandedBg : Theme.chevronCollapsedBg

                    Canvas {
                        anchors.centerIn: parent
                        width: 14; height: 14
                        opacity: Theme.levelRowChevron
                        rotation: rowRoot.isExpanded ? 0 : -90
                        Behavior on rotation { NumberAnimation { duration: 120 } }

                        onPaint: {
                            var ctx = getContext("2d")
                            ctx.clearRect(0, 0, width, height)
                            ctx.strokeStyle = Theme.primaryText
                            ctx.lineWidth = 1.8
                            ctx.lineCap = "round"
                            ctx.lineJoin = "round"
                            ctx.beginPath()
                            ctx.moveTo(2.5, 5)
                            ctx.lineTo(7, 9.5)
                            ctx.lineTo(11.5, 5)
                            ctx.stroke()
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: rowRoot.toggleExpand()
                    }
                }
            }

            AppIconBadge {
                Layout.preferredWidth: 24; Layout.preferredHeight: 24
                opacity: rowRoot.isChild ? Theme.levelChildIcon : 1.0
                iconSource: rowRoot.iconSource
                iconKind: rowRoot.iconKind
                badgeColor: rowRoot.iconColor
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 142
                text: rowRoot.appName
                elide: Text.ElideRight
                font.family: Theme.fontSans
                font.pixelSize: Theme.fsSmall
                font.weight: rowRoot.isChild ? Font.Normal : Font.DemiBold
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 255
                text: rowRoot.path
                elide: Text.ElideMiddle
                opacity: Theme.levelPathText
                font.family: Theme.fontMono
                font.pixelSize: 14
                font.weight: Font.Normal
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 143
                text: rowRoot.processName
                elide: Text.ElideRight
                font.family: Theme.fontMono; font.pixelSize: 14; font.weight: Font.Normal
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 158
                text: rowRoot.description
                elide: Text.ElideRight
                font.family: Theme.fontSans; font.pixelSize: Theme.fsSmall; font.weight: Font.Normal
                color: Theme.primaryText
            }

            Repeater {
                model: [
                    { color: Theme.cpuColor },
                    { color: Theme.ramColor },
                    { color: Theme.networkColor }
                ]

                delegate: Item {
                    required property var modelData
                    required property int index

                    readonly property string metricValue: index === 0 ? rowRoot.cpuText
                                                        : (index === 1 ? rowRoot.ramText : rowRoot.netText)
                    readonly property real metricRatio: index === 0 ? rowRoot.cpuRatio
                                                    : (index === 1 ? rowRoot.ramRatio : rowRoot.netRatio)

                    Layout.fillWidth: true; Layout.preferredHeight: 30
                    Layout.preferredWidth: index === 0 ? 81 : (index === 1 ? 94 : 97)

                    Item {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: rowRoot.hasBar ? 134 : metricText.implicitWidth
                        height: 30

                        Rectangle {
                            visible: rowRoot.hasBar
                            x: 8; y: 13
                            width: 50; height: 4
                            radius: 2
                            color: modelData.color; opacity: Theme.levelMeterTrack
                        }

                        Rectangle {
                            visible: rowRoot.hasBar
                            x: 8; y: 13
                            height: 4
                            radius: 2
                            color: modelData.color
                            width: (metricRatio <= 0) ? 0 : Math.max(3, Math.min(50, Math.round(50 * metricRatio)))
                        }

                        Text {
                            id: metricText
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: metricValue
                            font.family: Theme.fontMono; font.pixelSize: 15; font.weight: Font.Normal
                            color: Theme.primaryText
                        }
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
                    case "terminal": return ">_"
                    case "audio":    return "ılı"
                    default:         return "⚙"
                }
            }
        }
    }
}