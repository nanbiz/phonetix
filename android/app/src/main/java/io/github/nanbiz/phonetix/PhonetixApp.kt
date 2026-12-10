package io.github.nanbiz.phonetix

import android.app.Application
import io.sentry.Sentry
import io.sentry.android.core.SentryAndroid

/**
 * Failures sent to the project's error tracker (GlitchTip, which speaks Sentry's protocol): a
 * crash, a hang, a native crash in the core, and what [reported] is handed.
 *
 * A report carries the error, where in Phonetix it happened, the version and the phone's model
 * and Android version. Never what the reader was reading: no screen text, no word, no
 * breadcrumbs of what happened before, no screenshot, no IP address (PRIVACY.md).
 */
class PhonetixApp : Application() {
    override fun onCreate() {
        super.onCreate()
        if (BuildConfig.REPORT_DSN.isEmpty()) {
            android.util.Log.w("Phonetix", "this build has no error report address; failures are only logged")
            return
        }
        SentryAndroid.init(this) { options ->
            options.dsn = BuildConfig.REPORT_DSN
            options.release = "phonetix@${BuildConfig.VERSION_NAME}"
            options.environment = "android"
            options.isSendDefaultPii = false
            options.maxBreadcrumbs = 0
            options.isAttachScreenshot = false
            options.isAttachViewHierarchy = false
            options.isEnableUserInteractionBreadcrumbs = false
            options.setBeforeSend { event, _ ->
                event.request = null
                event.user = null
                event.breadcrumbs = null
                event.serverName = null
                event.contexts.device?.id = null
                event
            }
        }
    }
}

/** Something failed that was caught: logged, and sent where this build reports. */
fun reported(what: String, error: Throwable) {
    android.util.Log.e("Phonetix", what, error)
    Sentry.withScope { scope ->
        scope.setTag("what", what)
        Sentry.captureException(error)
    }
}
