// SPDX-License-Identifier: LGPL-2.1-or-later
// IceSuite Hello (Qt), from icesuite-release's samples/windows-qt (MIT). `--selftest <file>` as there; `--steam …`
// makes icesuite-desktop's Steam calls as an app does and prints the library's answer (see samples/README.md).
#include "icesuite_desktop.h"

#include <QApplication>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLabel>

#include <cstdio>
#include <memory>

namespace {
const char *kAppId = "org.example.IceSuiteHelloQt";

struct ContextFree { void operator()(isd_context *c) const { isd_context_free(c); } };

int steamMode(const QStringList &args)
{
    const qsizetype i = args.indexOf(QStringLiteral("--steam"));
    const QString op = i + 1 < args.size() ? args.at(i + 1) : QString();
    const bool closed = args.contains(QStringLiteral("--steam-closed"));
    QString dir = qEnvironmentVariable("ICESUITE_HELLO_STEAM_DIR");
    if (dir.isEmpty())
        dir = QFileInfo(args.at(0)).absoluteDir().filePath(QStringLiteral("steam"));
    QJsonObject opts{{QStringLiteral("app_id"), QString::fromLatin1(kAppId)},
                     {QStringLiteral("app_name"), QStringLiteral("IceSuite Hello (Qt)")},
                     {QStringLiteral("steam_config"), QDir(dir).filePath(QStringLiteral("steam-shortcut.json"))}};
    const QByteArray optsJson = QJsonDocument(opts).toJson(QJsonDocument::Compact);
    std::unique_ptr<isd_context, ContextFree> ctx(isd_context_new(optsJson.constData()));
    if (!ctx) {
        std::fprintf(stderr, "icesuite-desktop: %s\n", isd_last_error());
        return 2;
    }
    const QByteArray request = closed ? QByteArrayLiteral("{\"steam_closed\": true}") : QByteArrayLiteral("{}");
    char *out = nullptr;
    if (op == QLatin1String("status"))
        out = isd_steam_status(ctx.get());
    else if (op == QLatin1String("add"))
        out = isd_steam_add(ctx.get(), request.constData());
    else if (op == QLatin1String("refresh"))
        out = isd_steam_refresh_art(ctx.get(), request.constData());
    else if (op == QLatin1String("remove"))
        out = isd_steam_remove(ctx.get(), request.constData());
    else if (op == QLatin1String("decline")) {
        if (isd_steam_decline_offer(ctx.get()) != 0) {
            std::fprintf(stderr, "icesuite-desktop: %s\n", isd_last_error());
            return 1;
        }
        std::printf("{\"offer_declined\":true}\n");
        return 0;
    } else {
        std::fprintf(stderr, "usage: IceSuiteHelloQt --steam status|add|refresh|remove|decline [--steam-closed]\n");
        return 2;
    }
    if (!out) {
        std::fprintf(stderr, "icesuite-desktop: %s\n", isd_last_error());
        return 1;
    }
    // An app would show this with its own widgets; the sample prints it, and the shared wording for it.
    const QJsonObject r = QJsonDocument::fromJson(out).object();
    std::printf("%s\n", out);
    isd_string_free(out);
    if (r.value(QStringLiteral("outcome")) == QLatin1String("steam_may_be_running")) {
        char *ask = isd_message(ctx.get(), "steam.quit_first.body", nullptr);
        std::fprintf(stderr, "%s\n", ask ? ask : "");
        isd_string_free(ask);
    }
    return 0;
}
}  // namespace

int main(int argc, char *argv[])
{
    QStringList args;
    for (int i = 0; i < argc; ++i)
        args << QString::fromLocal8Bit(argv[i]);
    if (args.contains(QStringLiteral("--steam")))
        return steamMode(args);
    QApplication app(argc, argv);
    const qsizetype i = args.indexOf(QStringLiteral("--selftest"));
    if (i >= 0 && i + 1 < args.size()) {
        QFile out(args.at(i + 1));
        if (!out.open(QIODevice::WriteOnly | QIODevice::Text))
            return 2;
        out.write(QStringLiteral("ok %1 %2\n").arg(QStringLiteral(APP_VERSION), QApplication::platformName()).toUtf8());
        return 0;
    }
    QLabel label(QStringLiteral("IceSuite Hello (Qt) " APP_VERSION));
    label.setMinimumSize(360, 120);
    label.setAlignment(Qt::AlignCenter);
    label.show();
    return app.exec();
}
