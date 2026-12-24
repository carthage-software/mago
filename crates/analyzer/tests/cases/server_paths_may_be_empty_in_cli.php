<?php

declare(strict_types=1);

function server_paths_may_be_empty(): bool
{
    return $_SERVER['SCRIPT_FILENAME'] === ''
        || ($_SERVER['DOCUMENT_ROOT'] ?? '') === ''
        || ($_SERVER['PATH_TRANSLATED'] ?? '') === '';
}
