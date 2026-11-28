<?php

declare(strict_types=1);

/** @param non-empty-string $s */
function url_encoding_take(string $s): void {}

/** @param non-empty-string $input */
function url_encoding_of_non_empty(string $input): void
{
    url_encoding_take(urlencode($input));
    url_encoding_take(rawurlencode($input));
    url_encoding_take(urldecode($input));
    url_encoding_take(rawurldecode($input));
}

/** @return '' */
function url_encoding_of_empty(): string
{
    return urlencode('');
}

function url_encoding_of_any(string $input): void
{
    url_encoding_take(urlencode($input));
}
