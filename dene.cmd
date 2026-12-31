@echo off
rem Opens the test Kuana with LearnAlongAI; close this window last.
title LearnAlongAI
node "%~dp0tools\try.mjs" %*
if errorlevel 1 pause
