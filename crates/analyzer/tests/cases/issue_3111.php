<?php

declare(strict_types=1);

final class Issue3111Response {}

abstract class Issue3111AuthenticationPlugin
{
    public function rememberCredentials(): Issue3111Response|null
    {
        return null;
    }

    public function forgetCredentials(): Issue3111Response|null // @mago-expect analysis:overly-wide-return-type
    {
        return null;
    }
}

abstract class Issue3111SessionPlugin extends Issue3111AuthenticationPlugin {}

final class Issue3111CookieAuthentication extends Issue3111SessionPlugin
{
    public function rememberCredentials(): Issue3111Response|null
    {
        return new Issue3111Response();
    }
}
