import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.bindle.wizard

// The update window (`bindle-gui --upgrade`, `bindleup --gui`): the
// wizard's look and parts over bindleup's plan. Check lists what each
// stage would do, with a switch where there is a choice; Update runs it and
// ends on the results.
ThemedWindow {
    id: root

    // 0 Check, 1 Update (running, then the results).
    property int page: 0
    readonly property var check: JSON.parse(backend.checkJson || '{"state": "checking"}')
    readonly property var run: JSON.parse(backend.runJson || '{"state": "idle"}')
    readonly property bool checking: check.state === "checking"
    readonly property bool running: run.state === "running"
    readonly property bool ended: ["done", "failed", "error"].includes(run.state)

    title: "bindleUP · System update"
    width: Kirigami.Units.gridUnit * 56
    height: Kirigami.Units.gridUnit * 36
    minimumWidth: Kirigami.Units.gridUnit * 36
    minimumHeight: Kirigami.Units.gridUnit * 26
    themeBackend: backend

    UpgradeBackend {
        id: backend
    }

    readonly property var releaseNotes: JSON.parse(backend.releaseNotesJson || '{"state": "none"}')

    Component.onCompleted: {
        if (backend.screenshotDir === "")
            backend.startCheck();
        if (root.releaseNotes.state === "show")
            notesDialog.open();
    }

    // The Bindle the last run installed (`--go`): it goes on with that run, without a click.
    property bool wentOn: false
    Connections {
        target: backend
        function onCheckJsonChanged() {
            const c = JSON.parse(backend.checkJson || "{}");
            if (!backend.go || root.wentOn || root.page !== 0 || c.state !== "ready" || (c.work || 0) === 0)
                return;
            root.wentOn = true;
            root.page = 1;
            backend.startRun();
        }
    }

    // After Bindle updated itself: what this release brings, once.
    ReleaseNotesDialog {
        id: notesDialog
        notes: root.releaseNotes
        canOpen: (root.check.newFeatures || 0) > 0
        onOpenWhatsNew: backend.openBindle()
        onDismissed: backend.dismissReleaseNotes()
    }

    function primaryLabel() {
        if (root.page === 0) {
            if (root.check.state === "error")
                return "Check again";
            return (root.check.work || 0) > 0 ? "Update now" : "Close";
        }
        return "Close";
    }
    function primary() {
        if (root.page === 0 && root.check.state === "error") {
            backend.startCheck();
        } else if (root.page === 0 && (root.check.work || 0) > 0) {
            root.page = 1;
            backend.startRun();
        } else {
            Qt.quit();
        }
    }

    header: HeaderBar {
        QQC2.Label {
            text: "System update"
            color: Theme.textMuted
        }
        Pill {
            visible: backend.dryRun || backend.sandbox !== "" || backend.screenshotDir !== ""
            text: "rehearsal: nothing changes"
            tone: "warning"
        }
        Item {
            Layout.fillWidth: true
        }
        StepBar {
            steps: ["Check", "Update", "Done"]
            current: root.page === 0 ? 0 : root.ended ? 2 : 1
            reached: current
            locked: true
        }
    }

    StackLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        currentIndex: root.page

        UpgradeCheckPage {
            id: checkPage
            check: root.check
            onToggled: id => backend.toggle(id)
            onOpenLink: url => Qt.openUrlExternally(url)
            onOpenBindle: backend.openBindle()
        }
        UpgradeRunPage {
            id: runPage
            run: root.run
            onRestart: backend.reboot()
            onTerminal: onlyAur => backend.openTerminal(onlyAur)
            onOpenLog: path => Qt.openUrlExternally("file://" + path)
            onOpenBindle: backend.openBindle()
            onReopen: backend.reopen()
        }
    }

    footer: WindowBar {
        footer: true

        QQC2.Label {
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: root.running ? "Keep the computer on until this finishes."
                : backend.notice !== "" ? backend.notice
                : root.page === 0 && root.check.state === "ready"
                    ? ((root.check.work || 0) === 0 ? "Everything is up to date."
                        : root.check.work + (root.check.work === 1 ? " stage has" : " stages have") + " work to do.")
                : ""
            color: Theme.textMuted
            elide: Text.ElideRight
        }
        // What went wrong ("Couldn't open a terminal: …"), whole, even where the line is cut short.
        UqCopy {
            objectName: "noticeCopy"
            copyText: backend.notice
        }
        ActionButton {
            visible: !root.running && !root.checking
            primary: true
            text: root.primaryLabel()
            onClicked: root.primary()
        }
    }

    // `--screenshots <dir>`: the sample system, each page saved, then quit.
    ShotDriver {
        id: shots

        appBackend: backend
        busy: root.running || root.run.state === "idle"
        plan: [
            { name: "u1-checking" },
            { name: "u2-check", check: true },
            { name: "u2b-check-details", details: true },
            // The news read, then a dry run of the sample.
            { name: "u3-done", run: true },
            { name: "u3b-done-log", log: true },
            // A laptop where the update must wait, and a restart that isn't safe.
            { name: "u4-check-held", sample: "held" },
            { name: "u5-done-held", run: true, keepNews: true },
            { name: "u6-release-notes", notes: true }
        ]
        onShoot: s => {
            if (s.notes) {
                backend.sampleReleaseNotes();
                notesDialog.open();
                return;
            }
            if (s.check)
                backend.startCheck();
            if (s.details)
                checkPage.openAll = true;
            if (s.sample) {
                backend.loadSample(s.sample);
                runPage.logOpen = false;
                root.page = 0;
            }
            if (s.run) {
                if (!s.keepNews)
                    backend.toggle("news");
                root.page = 1;
                backend.startRun();
                shots.waiting = true;
            }
            if (s.log)
                runPage.logOpen = true;
        }
    }
}
