<?php

declare(strict_types=1);

$handle = curl_init();
// @mago-expect analysis:possibly-false-argument
curl_setopt_array($handle, [CURLOPT_RETURNTRANSFER => true]);

if ($handle !== false) {
    curl_setopt_array($handle, [CURLOPT_RETURNTRANSFER => true]);
}
