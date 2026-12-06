pragma Singleton
import QtQuick

QtObject {
    id: theme

    readonly property bool isDark: Qt.styleHints.colorScheme === Qt.Dark

    readonly property color windowBackground: isDark ? "#070216" : "#f5f8ff"
    readonly property color surfaceBackground: isDark ? "#0f0924" : "#ffffff"
    readonly property color primaryText: isDark ? "#f5f8ff" : "#1a1a1a"
    readonly property color controlText: isDark ? "#f5f8ff" : "#000000"
    readonly property color accentHover: "#622eff"

    readonly property color cpuColor: "#14aae1"
    readonly property color ramColor: "#14e1b1"
    readonly property color diskColor: "#14e14b"
    readonly property color networkColor: "#44e114"

    readonly property color controlFill: Qt.rgba(98 / 255, 46 / 255, 255 / 255, 0.20)
    readonly property color controlBorder: isDark
        ? Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.25)
        : Qt.rgba(26 / 26, 26 / 26, 26 / 26, 0.25)

    readonly property color toolbarBorder: isDark
        ? Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.35)
        : Qt.rgba(26 / 26, 26 / 26, 26 / 26, 0.35)

    readonly property color cardBorder: isDark
        ? Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.14)
        : Qt.rgba(26 / 26, 26 / 26, 26 / 26, 0.14)

    readonly property color rowDivider: isDark
        ? Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.08)
        : Qt.rgba(26 / 26, 26 / 26, 26 / 26, 0.075)

    readonly property color tableHeaderBg: isDark
        ? Qt.rgba(7 / 255, 2 / 255, 22 / 255, 0.82)
        : Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.82)

    readonly property color groupHeaderBg: isDark
        ? Qt.rgba(7 / 255, 2 / 255, 22 / 255, 0.94)
        : Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.94)

    readonly property color expandedRowBg: Qt.rgba(98 / 255, 46 / 255, 255 / 255, 0.065)
    readonly property color childRowBg: isDark
        ? Qt.rgba(7 / 255, 2 / 255, 22 / 255, 0.60)
        : Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.60)
    readonly property color zebraRowBg: isDark
        ? Qt.rgba(7 / 255, 2 / 255, 22 / 255, 0.36)
        : Qt.rgba(245 / 255, 248 / 255, 255 / 255, 0.36)

    readonly property color chevronExpandedBg: Qt.rgba(98 / 255, 46 / 255, 255 / 255, 0.13)
    readonly property color chevronCollapsedBg: Qt.rgba(98 / 255, 46 / 255, 255 / 255, 0.075)

    readonly property int sp1: 4
    readonly property int sp2: 8
    readonly property int sp4: 16
    readonly property int sp8: 32

    readonly property string fontSans: "Inter"
    readonly property string fontMono: "Roboto Mono"
    readonly property int fsSmall: 16
    readonly property int fsBase: 19
    readonly property int fsBig: 22
    readonly property int fsMetricTotal: 24

    readonly property real levelMeterTrack: 0.17
    readonly property real levelTreeGuide: 0.27
    readonly property real levelChildIcon: 0.62
    readonly property real levelPathText: 0.72
    readonly property real levelDropdownChevron: 0.75
    readonly property real levelRowChevron: 0.82
}