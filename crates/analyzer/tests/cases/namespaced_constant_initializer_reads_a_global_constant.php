<?php

declare(strict_types=1);

namespace {
    const NAMESPACED_FALLBACK_LIMIT = 10;
}

namespace NamespacedFallback {
    const TWICE = NAMESPACED_FALLBACK_LIMIT * 2;

    /** @return 20 */
    function twice(): int
    {
        return TWICE;
    }
}
