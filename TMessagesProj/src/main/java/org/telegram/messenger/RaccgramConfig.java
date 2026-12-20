package org.telegram.messenger;

import android.content.Context;
import android.content.SharedPreferences;

public class RaccgramConfig {

    private static final String PREFS_NAME = "raccgram";

    private static volatile RaccgramConfig instance;

    public boolean showIdEnabled = true;
    public boolean hidePhoneEnabled = false;
    public boolean showDcEnabled = false;
    public boolean fastDownloadEnabled = false;
    public boolean secondsInMessagesEnabled = false;
    public boolean sendWithReturnEnabled = false;

    private RaccgramConfig() {
        SharedPreferences p = prefs();
        showIdEnabled = p.getBoolean("show_id", true);
        hidePhoneEnabled = p.getBoolean("hide_phone", false);
        showDcEnabled = p.getBoolean("show_dc", false);
        fastDownloadEnabled = p.getBoolean("fast_download", false);
        secondsInMessagesEnabled = p.getBoolean("seconds_in_messages", false);
        sendWithReturnEnabled = p.getBoolean("send_with_return", false);
    }

    public static RaccgramConfig getInstance() {
        if (instance == null) {
            synchronized (RaccgramConfig.class) {
                if (instance == null) {
                    instance = new RaccgramConfig();
                }
            }
        }
        return instance;
    }

    private static SharedPreferences prefs() {
        return ApplicationLoader.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
    }

    public boolean has(String key) {
        return prefs().contains(key);
    }

    public boolean isEnabled(String key) {
        return prefs().getBoolean(key, "show_id".equals(key)
            || "show_tab_names".equals(key)
            || "chat_swipe_options".equals(key)
            || "delete_chat_swipe".equals(key)
            || "gallery_camera".equals(key)
            || "gallery_camera_preview".equals(key)
            || "scroll_next_channel".equals(key)
            || "scroll_next_topic".equals(key)
            || "hide_keyboard_on_scroll".equals(key));
    }

    public void setEnabled(String key, boolean value) {
        prefs().edit().putBoolean(key, value).apply();
        switch (key) {
            case "show_id":
                showIdEnabled = value;
                break;
            case "hide_phone":
                hidePhoneEnabled = value;
                break;
            case "show_dc":
                showDcEnabled = value;
                break;
            case "fast_download":
                fastDownloadEnabled = value;
                break;
            case "seconds_in_messages":
                secondsInMessagesEnabled = value;
                break;
            case "send_with_return":
                sendWithReturnEnabled = value;
                MessagesController.getGlobalMainSettings().edit().putBoolean("send_by_enter", value).apply();
                break;
        }
    }

    public void setShowIdEnabled(boolean value) {
        setEnabled("show_id", value);
    }

    public void setHidePhoneEnabled(boolean value) {
        setEnabled("hide_phone", value);
    }

    public void setShowDcEnabled(boolean value) {
        setEnabled("show_dc", value);
    }

    public void setFastDownloadEnabled(boolean value) {
        setEnabled("fast_download", value);
    }

    public void setSecondsInMessagesEnabled(boolean value) {
        setEnabled("seconds_in_messages", value);
    }

    public void setSendWithReturnEnabled(boolean value) {
        setEnabled("send_with_return", value);
    }
}
