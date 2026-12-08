import QtQuick

// Playforge – Splash «Yozakura».
// Nachthimmel im Verlauf, Emblem im Mondlicht, weiche Balken – keine Kanten.
Rectangle {
    id: root
    gradient: Gradient {
        orientation: Gradient.Vertical
        GradientStop { position: 0.0; color: "#120f24" }
        GradientStop { position: 0.55; color: "#1c1736" }
        GradientStop { position: 1.0; color: "#221b3c" }
    }

    property int stage
    property real unit: Math.min(root.width, root.height) / 100

    // Mondlicht hinter dem Emblem
    Rectangle {
        anchors.centerIn: emblemColumn.center
        width: root.unit * 46
        height: width
        radius: width / 2
        color: "#fff6ee"
        opacity: 0.10
    }

    Column {
        id: emblemColumn
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -root.unit * 4
        spacing: root.unit * 2.2

        Image {
            id: emblem
            anchors.horizontalCenter: parent.horizontalCenter
            source: "images/playforge-logo.svg"
            sourceSize.width: Math.min(root.width, root.height) * 0.20
            sourceSize.height: Math.min(root.width, root.height) * 0.20
            fillMode: Image.PreserveAspectFit
            asynchronous: true
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "PLAYFORGE"
            color: "#fff6ee"
            font.family: "Geist, Noto Sans, sans-serif"
            font.pixelSize: Math.max(22, root.height * 0.050)
            font.weight: Font.DemiBold
            font.letterSpacing: font.pixelSize * 0.10
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "yozakura · arch linux · gaming"
            color: "#f2a6b8"
            font.family: "Geist Mono, monospace"
            font.pixelSize: Math.max(10, root.height * 0.014)
            font.letterSpacing: font.pixelSize * 0.14
            opacity: 0.9
        }
    }

    // Weicher Fortschrittsbalken mit Lichtpunkt an der Spitze
    Item {
        id: track
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.height * 0.16
        width: root.width * 0.30
        height: Math.max(6, root.height * 0.008)

        readonly property real fraction: Math.max(0.05, Math.min(1, root.stage / 5))

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: "#2e264c"
            border.color: "#3a325a"
            border.width: 1
        }

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            radius: height / 2
            width: parent.width * track.fraction
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: "#b05c78" }
                GradientStop { position: 1.0; color: "#f2a6b8" }
            }
            Behavior on width { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
        }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            x: parent.width * track.fraction - height / 2
            width: height * 1.7
            height: height * 1.7
            radius: width / 2
            color: "#fff6ee"
            opacity: 0.85
        }
    }

    Text {
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.leftMargin: root.width * 0.06
        anchors.bottomMargin: root.height * 0.05
        text: "yozakura"
        color: "#8c82a4"
        font.family: "Geist Mono, monospace"
        font.pixelSize: Math.max(9, root.height * 0.012)
    }

    Text {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: root.width * 0.06
        anchors.bottomMargin: root.height * 0.05
        text: root.stage >= 5 ? "willkommen zurück" : "bereitet die Sitzung vor …"
        color: "#8c82a4"
        font.family: "Geist Mono, monospace"
        font.pixelSize: Math.max(9, root.height * 0.012)
    }
}
