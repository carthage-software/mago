<?php

declare(strict_types=1);

function certificate_request(OpenSSLAsymmetricKey $key): void
{
    \Mago\confirm(openssl_csr_new([], $key), 'OpenSSLCertificateSigningRequest|bool');
}

function certificate_objects(OpenSSLCertificate $certificate): void
{
    openssl_cms_encrypt('in', 'out', $certificate, null);
    openssl_cms_encrypt('in', 'out', [$certificate], null);
    openssl_pkcs7_decrypt('in', 'out', $certificate);
}

function socket_streams(Socket $socket): void
{
    $stream = socket_export_stream($socket);
    \Mago\confirm($stream, 'false|resource');
    if ($stream !== false) {
        fclose($stream);
    }
}
