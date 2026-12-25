// The app as the assistant of Android: what the button and the gesture of the assistant reach. It
// reads nothing of the screen it is called over.
package anarchy.app.assistant

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.service.voice.VoiceInteractionService
import android.service.voice.VoiceInteractionSession
import android.service.voice.VoiceInteractionSessionService
import android.speech.RecognitionService
import android.speech.SpeechRecognizer

/** Bound by the system alone, which the manifest holds to. */
class AssistService : VoiceInteractionService() {
    override fun onReady() {
        super.onReady()
        // Whatever the person set for other assistants, this one is given neither.
        setDisabledShowContext(VoiceInteractionSession.SHOW_WITH_ASSIST or VoiceInteractionSession.SHOW_WITH_SCREENSHOT)
    }

    override fun onLaunchVoiceAssistFromKeyguard() = showSession(Bundle(), 0)
}

class AssistSessionService : VoiceInteractionSessionService() {
    override fun onNewSession(args: Bundle?): VoiceInteractionSession = Session(this)
}

/** It draws nothing of its own: it opens "Falar" over what was on the screen. */
private class Session(
    context: Context,
) : VoiceInteractionSession(context) {
    override fun onPrepareShow(
        args: Bundle?,
        showFlags: Int,
    ) {
        super.onPrepareShow(args, showFlags)
        setUiEnabled(false)
    }

    override fun onShow(
        args: Bundle?,
        showFlags: Int,
    ) {
        super.onShow(args, showFlags)
        startAssistantActivity(Intent(context, AssistActivity::class.java))
        hide()
    }
}

/**
 * The system only takes as assistant an app that also writes down speech. This one does not: the
 * app has its own microphone, so whoever asks is told so.
 */
class NoRecognition : RecognitionService() {
    override fun onStartListening(
        recognizerIntent: Intent?,
        listener: Callback?,
    ) {
        listener?.error(SpeechRecognizer.ERROR_CLIENT)
    }

    override fun onCancel(listener: Callback?) = Unit

    override fun onStopListening(listener: Callback?) = Unit
}
