// The way back from the browser at the end of a sign-in to a service: the page of the server hands the app
// a link, which closes the tab of the browser and finishes where the person was.
package anarchy.app

import android.app.Activity
import android.content.Intent
import android.os.Bundle

class SignInReturn : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        startActivity(
            Intent(this, MainActivity::class.java)
                .setData(intent.data)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
        )
        finish()
    }
}
