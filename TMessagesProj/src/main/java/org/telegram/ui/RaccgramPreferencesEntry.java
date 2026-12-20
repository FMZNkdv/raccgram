package org.telegram.ui;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.graphics.PorterDuff;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.telegram.messenger.AndroidUtilities;
import org.telegram.messenger.ApplicationLoader;
import org.telegram.messenger.NotificationCenter;
import org.telegram.messenger.R;
import org.telegram.messenger.RaccgramConfig;
import org.telegram.ui.ActionBar.Theme;
import org.telegram.ui.Cells.TextCheckCell;
import org.telegram.ui.Components.LayoutHelper;
import org.telegram.ui.Components.RecyclerListView;
import org.telegram.ui.Components.UItem;
import org.telegram.ui.Components.UniversalAdapter;
import org.telegram.ui.Components.UniversalFragment;

import java.util.ArrayList;

public class RaccgramPreferencesEntry extends UniversalFragment {

    private static final int ID_SHOW_ID = 1;
    private static final int ID_HIDE_PHONE = 2;
    private static final int ID_SHOW_DC = 3;
    private static final int ID_FAST_DOWNLOAD = 4;
    private static final int ID_SECONDS = 5;
    private static final int ID_SEND_WITH_RETURN = 6;
    private static final int ID_SHOW_REG_DATE = 7;
    private static final int ID_SHOW_CREATION_DATE = 8;
    private static final int ID_CONFIRM_CALLS = 9;
    private static final int ID_WARN_STORIES = 10;
    private static final int ID_DISABLE_SWIPE_RECORD_STORY = 11;
    private static final int ID_SHOW_REPOST_TO_STORY = 12;
    private static final int ID_STORY_STEALTH = 13;
    private static final int ID_SEND_LARGE_PHOTOS = 14;
    private static final int ID_STICKER_TIMESTAMP = 15;
    private static final int ID_START_REAR_CAM = 16;
    private static final int ID_CONTEXT_SAVE_TO_CLOUD = 17;
    private static final int ID_CONTEXT_HIDE_FORWARD_NAME = 18;
    private static final int ID_CONTEXT_SELECT_FROM_USER = 19;
    private static final int ID_CONTEXT_RESTRICT = 20;
    private static final int ID_CONTEXT_REPORT = 21;
    private static final int ID_CONTEXT_REPLY = 22;
    private static final int ID_CONTEXT_PIN = 23;
    private static final int ID_CONTEXT_SAVE_MEDIA = 24;
    private static final int ID_CONTEXT_MESSAGE_REPLIES = 25;
    private static final int ID_CONTEXT_JSON = 26;
    private static final int ID_HIDE_TAB_BAR = 27;
    private static final int ID_SHOW_TAB_NAMES = 28;
    private static final int ID_TAB_SEARCH = 29;
    private static final int ID_FOLDERS_AT_BOTTOM = 30;
    private static final int ID_ALL_CHATS_HIDDEN = 31;
    private static final int ID_COMPACT_FOLDER_NAMES = 32;
    private static final int ID_ALL_CHATS_TITLE_SHORT = 33;
    private static final int ID_REMEMBER_LAST_FOLDER = 34;
    private static final int ID_COMPACT_CHAT_LIST = 35;
    private static final int ID_COMPACT_MESSAGE_PREVIEW = 36;
    private static final int ID_CHAT_SWIPE_OPTIONS = 37;
    private static final int ID_DELETE_CHAT_SWIPE = 38;
    private static final int ID_HIDE_REACTIONS = 39;
    private static final int ID_WIDE_CHANNEL_POSTS = 40;
    private static final int ID_DOUBLE_TAP_EDIT = 41;
    private static final int ID_SNAP_DELETION_EFFECT = 42;
    private static final int ID_GALLERY_CAMERA = 43;
    private static final int ID_GALLERY_CAMERA_PREVIEW = 44;
    private static final int ID_SCROLL_NEXT_CHANNEL = 45;
    private static final int ID_SCROLL_NEXT_TOPIC = 46;
    private static final int ID_COMBINED_MEDIA_VIEWER = 47;
    private static final int ID_VIDEO_CONTROLS_FOOTER = 48;
    private static final int ID_SWIPE_VIDEO_PIP = 49;
    private static final int ID_DEFAULT_EMOJIS_FIRST = 50;
    private static final int ID_HIDE_ACCOUNT_IN_NOTIFICATIONS = 51;

    private static final String[] KEYS = {
        null,
        "show_id", "hide_phone", "show_dc", "fast_download", "seconds_in_messages", "send_with_return",
        "show_reg_date", "show_creation_date", "confirm_calls", "warn_stories", "disable_swipe_record_story", "show_repost_to_story",
        "story_stealth_mode", "send_large_photos", "sticker_timestamp", "start_rear_cam", "context_save_to_cloud", "context_hide_forward_name",
        "context_select_from_user", "context_restrict", "context_report", "context_reply", "context_pin", "context_save_media",
        "context_message_replies", "context_json", "hide_tab_bar", "show_tab_names", "tab_bar_search", "folders_at_bottom",
        "all_chats_hidden", "compact_folder_names", "all_chats_title_short", "remember_last_folder", "compact_chat_list", "compact_message_preview",
        "chat_swipe_options", "delete_chat_swipe", "hide_reactions", "wide_channel_posts", "double_tap_edit", "snap_deletion_effect",
        "gallery_camera", "gallery_camera_preview", "scroll_next_channel", "scroll_next_topic", "combined_media_viewer", "video_controls_footer",
        "swipe_video_pip", "default_emojis_first", "hide_account_in_notifications",
    };

    private LogoHeaderCell logoCell;

    private String getVersionName() {
        try {
            PackageInfo pInfo = ApplicationLoader.applicationContext.getPackageManager().getPackageInfo(ApplicationLoader.applicationContext.getPackageName(), 0);
            return pInfo.versionName;
        } catch (Exception e) {
            return "";
        }
    }

    @Override
    protected boolean useSimpleActionBar() {
        return true;
    }

    @Override
    public View createView(Context context) {
        setHasOwnBackground(true);
        fragmentView = super.createView(context);
        listView.setSections();
        listView.setSectionsDrawBackground(true);
        return fragmentView;
    }

    @Override
    protected RecyclerListView getListViewForSimpleGlass() {
        return listView;
    }

    @Override
    public boolean isSupportEdgeToEdge() {
        return true;
    }

    @Override
    protected CharSequence getTitle() {
        return "Preferences";
    }

    @Override
    protected void fillItems(ArrayList<UItem> items, UniversalAdapter adapter) {
        if (logoCell == null) {
            logoCell = new LogoHeaderCell(getContext());
            logoCell.setVersion(getVersionName());
        }
        items.add(UItem.asCustomShadow(logoCell, LayoutHelper.WRAP_CONTENT));
        items.add(UItem.asHeader("Profiles"));
        addCheck(items, ID_SHOW_ID, "Show ID", R.drawable.settings_account);
        addCheck(items, ID_HIDE_PHONE, "Hide phone number", R.drawable.ic_lock_header);
        addCheck(items, ID_SHOW_DC, "Show DC", R.drawable.settings_data);
        addCheck(items, ID_SHOW_CREATION_DATE, "Creation date", R.drawable.msg_calendar);
        addCheck(items, ID_CONFIRM_CALLS, "Confirm calls", R.drawable.msg_calls);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Messages"));
        addCheck(items, ID_SECONDS, "Seconds in messages", R.drawable.outline_message_time_24);
        addCheck(items, ID_SEND_WITH_RETURN, "Send with Return", R.drawable.send_outline);
        items.add(UItem.asCheck(999, "Hide keyboard on scroll")
            .setChecked(RaccgramConfig.getInstance().isEnabled("hide_keyboard_on_scroll"))
            .onBind(view -> bindIcon(view, R.drawable.input_keyboard)));
        addCheck(items, ID_DOUBLE_TAP_EDIT, "Double tap to edit", R.drawable.msg_edit);
        addCheck(items, ID_HIDE_REACTIONS, "Hide reactions", R.drawable.msg_reactions);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Stories"));
        addCheck(items, ID_WARN_STORIES, "Warn before opening", R.drawable.msg_filled_stories);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Context menu"));
        addCheck(items, ID_CONTEXT_SAVE_TO_CLOUD, "Save to cloud", R.drawable.msg_gallery);
        addCheck(items, ID_CONTEXT_HIDE_FORWARD_NAME, "Hide forward name", R.drawable.msg_forward);
        addCheck(items, ID_CONTEXT_REPORT, "Report", R.drawable.msg_report);
        addCheck(items, ID_CONTEXT_REPLY, "Reply", R.drawable.msg_reply_small);
        addCheck(items, ID_CONTEXT_PIN, "Pin", R.drawable.msg_pin);
        addCheck(items, ID_CONTEXT_SAVE_MEDIA, "Save media", R.drawable.msg_sendfile);
        addCheck(items, ID_CONTEXT_MESSAGE_REPLIES, "Message replies", R.drawable.msg_reactions2);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Tabs"));
        addCheck(items, ID_HIDE_TAB_BAR, "Hide tab bar", R.drawable.msg_folders);
        addCheck(items, ID_SHOW_TAB_NAMES, "Tab names", R.drawable.msg_text_outlined);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Folders"));
        addCheck(items, ID_ALL_CHATS_HIDDEN, "Hide all chats", R.drawable.chats_archive);
        addCheck(items, ID_COMPACT_FOLDER_NAMES, "Compact folder names", R.drawable.files_folder);
        addCheck(items, ID_ALL_CHATS_TITLE_SHORT, "Short all chats title", R.drawable.iv_text2);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Chat list"));
        addCheck(items, ID_COMPACT_CHAT_LIST, "Compact chat list", R.drawable.iv_list);
        addCheck(items, ID_COMPACT_MESSAGE_PREVIEW, "Compact preview", R.drawable.iv_text);
        addCheck(items, ID_CHAT_SWIPE_OPTIONS, "Chat swipe options", R.drawable.list_reorder);
        addCheck(items, ID_DELETE_CHAT_SWIPE, "Delete swipe option", R.drawable.msg_delete);
        items.add(UItem.asShadow(null));
        items.add(UItem.asHeader("Downloads"));
        addCheck(items, ID_FAST_DOWNLOAD, "Fast download", R.drawable.msg_premium_speed);
        items.add(UItem.asShadow(null));
    }

    private boolean isChecked(String key) {
        RaccgramConfig config = RaccgramConfig.getInstance();
        return config.isEnabled(key);
    }

    private void addCheck(ArrayList<UItem> items, int id, String title, int icon) {
        items.add(UItem.asCheck(id, title)
            .setChecked(isChecked(KEYS[id]))
            .onBind(view -> bindIcon(view, icon)));
    }

    @Override
    protected void onClick(UItem item, View view, int position, float x, float y) {
        try {
            if (item == null) {
                return;
            }
            String key = null;
            if (item.id >= 0 && item.id < KEYS.length) {
                key = KEYS[item.id];
            } else if (item.id == 999) {
                key = "hide_keyboard_on_scroll";
            }
            if (key == null) {
                return;
            }
            RaccgramConfig config = RaccgramConfig.getInstance();
            boolean value = !config.isEnabled(key);
            config.setEnabled(key, value);
            if (view instanceof TextCheckCell) {
                ((TextCheckCell) view).setChecked(value);
            } else if (listView != null && listView.adapter != null) {
                listView.adapter.update(true);
            }
            AndroidUtilities.runOnUIThread(() -> {
                try {
                    getNotificationCenter().postNotificationName(NotificationCenter.raccgramSettingsUpdated);
                } catch (Throwable ignore) {}
            });
        } catch (Throwable ignore) {}
    }

    @Override
    protected boolean onLongClick(UItem item, View view, int position, float x, float y) {
        return false;
    }

    private void bindIcon(View view, int resId) {
        TextCheckCell cell = (TextCheckCell) view;
        cell.setColorfullIcon(0, resId);
        View icon = cell.getChildAt(cell.getChildCount() - 1);
        if (icon instanceof ImageView) {
            icon.setBackground(null);
            ((ImageView) icon).setColorFilter(Theme.getColor(Theme.key_windowBackgroundWhiteGrayIcon), PorterDuff.Mode.MULTIPLY);
        }
    }

    private static class LogoHeaderCell extends LinearLayout {

        private final ImageView logoView;
        private final TextView titleTextView;
        private final TextView versionTextView;

        public LogoHeaderCell(Context context) {
            super(context);
            setOrientation(VERTICAL);
            setGravity(Gravity.CENTER_HORIZONTAL);
            setPadding(0, AndroidUtilities.dp(24), 0, AndroidUtilities.dp(20));

            logoView = new ImageView(context);
            logoView.setImageResource(R.drawable.racclogo);
            logoView.setScaleType(ImageView.ScaleType.FIT_CENTER);
            addView(logoView, LayoutHelper.createLinear(96, 96, Gravity.CENTER_HORIZONTAL));

            titleTextView = new TextView(context);
            titleTextView.setText("Raccgram");
            titleTextView.setTextSize(20);
            titleTextView.setTypeface(AndroidUtilities.bold());
            titleTextView.setGravity(Gravity.CENTER_HORIZONTAL);
            addView(titleTextView, LayoutHelper.createLinear(LayoutHelper.WRAP_CONTENT, LayoutHelper.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL, 0, 14, 0, 0));

            versionTextView = new TextView(context);
            versionTextView.setTextSize(13);
            versionTextView.setGravity(Gravity.CENTER_HORIZONTAL);
            addView(versionTextView, LayoutHelper.createLinear(LayoutHelper.WRAP_CONTENT, LayoutHelper.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL, 0, 4, 0, 0));

            updateColors();
        }

        private void updateColors() {
            logoView.setColorFilter(Theme.getColor(Theme.key_windowBackgroundWhiteBlackText), PorterDuff.Mode.SRC_IN);
            titleTextView.setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteBlackText));
            versionTextView.setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteGrayText2));
        }

        public void setVersion(String version) {
            versionTextView.setText(version);
            updateColors();
        }
    }
}
