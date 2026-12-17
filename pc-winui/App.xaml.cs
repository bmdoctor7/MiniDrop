using Microsoft.UI.Xaml;

namespace MiniDrop.UI;

public partial class App : Application
{
    private Window? _window;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var port = ParsePortArg(Environment.GetCommandLineArgs());
        _window = new MainWindow(port);
        _window.Activate();
    }

    private static int ParsePortArg(string[] argv)
    {
        for (int i = 0; i < argv.Length - 1; i++)
        {
            if (argv[i] == "--port" && int.TryParse(argv[i + 1], out int p) && p > 0 && p <= 65535)
            {
                return p;
            }
        }
        return 7878;
    }
}
