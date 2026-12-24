<?php

function handle_is_one(CurlHandle $handle): void
{
    $id = (int) $handle;
    if ($id === 1) {
        echo 'one';
    }
}

function multi_is_one(): void
{
    $id = (int) curl_multi_init();
    if ($id === 1) {
        echo 'one';
    }
}
