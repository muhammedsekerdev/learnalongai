@echo off
rem Opens the test Kuana with Kuana Dojo; close this window last.
title Kuana Dojo
node "%~dp0tools\try.mjs" %*
if errorlevel 1 pause
