<?php

declare(strict_types=1);

namespace Lib {
    const FLAG_A = 1;
    const FLAG_B = 2;
}

namespace App {
    use const E_ERROR as SORT_ASC;
    use const Lib\FLAG_A;
    use const Lib\FLAG_B as OTHER;

    /** @param int-mask-of<FLAG_A|OTHER> $mask */
    function mask(int $mask): int
    {
        if ($mask === 3) {
            return 3;
        }

        return 0;
    }

    /** @param int-mask-of<SORT_ASC> $mask */
    function shadowed(int $mask): bool
    {
        return $mask === 1;
    }

    /** @return FLAG_A */
    function flag(): int
    {
        return FLAG_A;
    }
}
