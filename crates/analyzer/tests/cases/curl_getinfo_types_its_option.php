<?php

declare(strict_types=1);

function curl_getinfo_status(CurlHandle $handle): int
{
    return curl_getinfo($handle, CURLINFO_RESPONSE_CODE);
}

function curl_getinfo_duration(CurlHandle $handle): float
{
    return curl_getinfo($handle, CURLINFO_TOTAL_TIME);
}

function curl_getinfo_url(CurlHandle $handle): string
{
    return curl_getinfo($handle, option: CURLINFO_EFFECTIVE_URL);
}

function curl_getinfo_content_type(CurlHandle $handle): string
{
    $type = curl_getinfo($handle, CURLINFO_CONTENT_TYPE);

    return is_string($type) ? $type : '';
}

/** @return list<string> */
function curl_getinfo_cookies(CurlHandle $handle): array
{
    return curl_getinfo($handle, CURLINFO_COOKIELIST);
}

function curl_getinfo_size(CurlHandle $handle, bool $total): int|float
{
    return curl_getinfo($handle, $total ? CURLINFO_SIZE_DOWNLOAD_T : CURLINFO_TOTAL_TIME);
}

function curl_getinfo_header(CurlHandle $handle): string
{
    // @mago-expect analysis:falsable-return-statement,invalid-return-statement
    return curl_getinfo($handle, CURLINFO_HEADER_OUT);
}
