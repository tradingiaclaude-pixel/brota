' Brota como app de escritorio: arranca el servidor oculto (si no est?? ya) y abre su propia ventana.
Set sh = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
sh.CurrentDirectory = fso.GetParentFolderName(WScript.ScriptFullName)

Function ServerUp()
  On Error Resume Next
  Set http = CreateObject("MSXML2.XMLHTTP")
  http.Open "GET", "http://127.0.0.1:8090/api/state", False
  http.Send
  ServerUp = (Err.Number = 0 And http.Status = 200)
End Function

If Not ServerUp() Then
  sh.Run "python server.py", 0, False
  For i = 1 To 20
    WScript.Sleep 300
    If ServerUp() Then Exit For
  Next
End If

' Ventana de app de Edge: sin barra de direcciones ni pesta??as
sh.Run "msedge --app=http://localhost:8090 --window-size=1440,900", 1, False
