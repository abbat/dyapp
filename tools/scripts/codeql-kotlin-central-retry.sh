#!/usr/bin/env bash
# A failed Gradle preflight may retry through the configured Central mirror.
set -eu

log=$1
grep -Eq 'Resource missing\. \[HTTP (GET|HEAD): https://repo\.maven\.apache\.org/maven2/' "$log" ||
    { grep -Fq 'https://repo.maven.apache.org/maven2/' "$log" &&
        grep -Fq 'Received status code 429 from server' "$log"; }
