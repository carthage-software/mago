<?php

declare(strict_types=1);

final class NamedHeader extends SoapHeader
{
    public function __construct()
    {
        parent::__construct('urn:example', 'name');
    }
}

function fail_with_language(SoapServer $server): void
{
    $server->fault('Server', 'failed', '', null, '', 'en');
}

function fault_language(): string
{
    $fault = new SoapFault('Server', 'failed', null, null, null, null, 'en');

    return $fault->lang;
}
