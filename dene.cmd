@echo off
rem Opens the test Kuana with Dojo; close this window last.
title Dojo
node "%~dp0tools\try.mjs" %*
if errorlevel 1 pause
