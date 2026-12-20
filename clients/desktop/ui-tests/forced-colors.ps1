param([Parameter(Mandatory = $true)][ValidateSet('enable', 'restore')][string]$Mode)

$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class SmokeContrast
{
    [StructLayout(LayoutKind.Sequential)]
    private struct HighContrast
    {
        public uint Size;
        public uint Flags;
        public IntPtr Scheme;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool SystemParametersInfo(
        uint action, uint parameter, ref HighContrast contrast, uint flags);

    [DllImport("kernel32.dll")]
    private static extern IntPtr LocalFree(IntPtr pointer);

    public static bool Set(bool enable)
    {
        var mode = new HighContrast { Size = (uint)Marshal.SizeOf(typeof(HighContrast)) };
        if (!SystemParametersInfo(0x0042, mode.Size, ref mode, 0))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        try
        {
            bool previous = (mode.Flags & 1) != 0;
            if (previous != enable)
            {
                mode.Flags = (mode.Flags & 0x1Eu) | (enable ? 1u : 0u);
                // Broadcast the change without writing a persistent preference.
                if (!SystemParametersInfo(0x0043, mode.Size, ref mode, 2))
                    throw new Win32Exception(Marshal.GetLastWin32Error());
            }
            return previous;
        }
        finally
        {
            if (mode.Scheme != IntPtr.Zero)
                LocalFree(mode.Scheme);
        }
    }
}
'@
[SmokeContrast]::Set($Mode -eq 'enable')
