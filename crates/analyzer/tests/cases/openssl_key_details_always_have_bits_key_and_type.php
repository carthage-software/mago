<?php

declare(strict_types=1);

/**
 * @return array{int, string, int}|null
 */
function key_summary(OpenSSLAsymmetricKey $key): ?array
{
    $details = openssl_pkey_get_details($key);
    if ($details === false) {
        return null;
    }

    return [$details['bits'], $details['key'], $details['type']];
}
