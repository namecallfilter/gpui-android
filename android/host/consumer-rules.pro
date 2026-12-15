# The app's library finds these by name.
-keep class io.github.namecallfilter.gpui.Bridge { *; }
-keepclassmembers class io.github.namecallfilter.gpui.GpuiView {
	long measureNode(int, int, float, int, float);
	void scrollContent(int, float, float);
	void insets(int, float, float, float, float);
}
# Android makes the fragment again by name.
-keep class io.github.namecallfilter.gpui.ResultFragment { <init>(); }
# The host makes each plugin that the manifest names by its name.
-keep class * implements io.github.namecallfilter.gpui.GpuiPlugin { public <init>(); }
# A plugin's manifest entry has this interface's name as its value, which the host compares with the class's name.
-keepnames interface io.github.namecallfilter.gpui.GpuiPlugin
