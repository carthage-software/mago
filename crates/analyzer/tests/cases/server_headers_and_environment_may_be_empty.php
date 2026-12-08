<?php

declare(strict_types=1);

function server_referer_is_empty(): bool
{
    return ($_SERVER['HTTP_REFERER'] ?? null) === '';
}

function server_auth_user_is_empty(): bool
{
    return ($_SERVER['PHP_AUTH_USER'] ?? null) === '';
}

function server_home_is_empty(): bool
{
    return ($_SERVER['HOME'] ?? null) === '';
}

function environment_path_is_empty(): bool
{
    return ($_ENV['PATH'] ?? null) === '';
}
