<?php

declare(strict_types=1);

if (!defined('GUARDED_DEFINE_DEBUG')) {
    define('GUARDED_DEFINE_DEBUG', false);
}

defined('GUARDED_DEFINE_VERBOSE') || define('GUARDED_DEFINE_VERBOSE', true);

!defined('GUARDED_DEFINE_RETRIES') && define('GUARDED_DEFINE_RETRIES', 3);

if (!defined('GUARDED_DEFINE_NAME')) {
    define('GUARDED_DEFINE_NAME', 'app');
}

function guarded_define_log(string $message): void
{
    if (GUARDED_DEFINE_DEBUG) {
        echo $message;
    }

    if (!GUARDED_DEFINE_VERBOSE) {
        echo $message;
    }

    if (GUARDED_DEFINE_RETRIES === 5) {
        echo $message;
    }

    if (GUARDED_DEFINE_NAME === 'App') {
        echo $message;
    }
}
