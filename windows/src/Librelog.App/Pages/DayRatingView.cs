using Librelog.App.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Librelog.App.Pages;

/// A day's rating, 1 to 10 (SPEC.md §8): one click sets it, clicking the
/// chosen number again clears it. No entry needed.
public sealed partial class DayRatingView : UserControl
{
    private readonly Button[] buttons = new Button[10];
    private string date = "";
    private int? rating;

    public DayRatingView()
    {
        var row = new Grid { ColumnSpacing = 4 };
        for (var i = 0; i < 10; i++)
        {
            var n = i + 1;
            var button = new Button
            {
                Content = n.ToString(),
                FontFamily = (Microsoft.UI.Xaml.Media.FontFamily)Application.Current.Resources["Mono"],
                HorizontalAlignment = HorizontalAlignment.Stretch,
                MinWidth = 0,
                Padding = new Thickness(0),
            };
            button.Click += (_, _) => _ = Rate(n);
            buttons[i] = button;
            row.ColumnDefinitions.Add(new ColumnDefinition());
            Grid.SetColumn(button, i);
            row.Children.Add(button);
        }
        Content = new StackPanel
        {
            Spacing = 6,
            Children =
            {
                new TextBlock { Text = "Day rating", Style = (Style)Application.Current.Resources["MutedText"] },
                row,
            },
        };
        Show();
    }

    /// The day shown, "YYYY-MM-DD". Setting it (again) reloads the rating.
    public string Date
    {
        get => date;
        set
        {
            if (value != date)
            {
                date = value;
                rating = null;
                Show();
            }
            _ = Load();
        }
    }

    private async Task Load()
    {
        var day = date;
        var value = await AppServices.Run(s => s.DayRating(day));
        if (day != date) return;
        rating = value;
        Show();
    }

    private async Task Rate(int n)
    {
        var day = date;
        int? next = rating == n ? null : n;
        rating = next;
        Show();
        await AppServices.Write(s => s.SetDayRating(day, next));
    }

    private void Show()
    {
        for (var i = 0; i < buttons.Length; i++)
        {
            var chosen = rating == i + 1;
            buttons[i].Style = (Style)Application.Current.Resources[chosen ? "PrimaryButton" : "PlainButton"];
            AutomationProperties.SetName(buttons[i], chosen ? $"{i + 1} out of 10, chosen" : $"{i + 1} out of 10");
        }
    }
}
