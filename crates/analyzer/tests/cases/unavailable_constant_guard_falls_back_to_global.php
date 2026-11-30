<?php

namespace {
    #[Mago\AvailableSince(80600)]
    const FUTURE_GLOBAL_CONST = 1;
}

namespace Lib {
    #[\Mago\AvailableSince(80600)]
    const FUTURE_LIB_CONST = 3;
}

namespace App\Sub {
    #[\Mago\AvailableSince(80600)]
    const FUTURE_SUB_CONST = 4;
}

namespace App {
    use const Lib\FUTURE_LIB_CONST;

    #[\Mago\AvailableSince(80600)]
    const FUTURE_APP_CONST = 2;

    function guarded_global_fallback(): int
    {
        if (\defined('FUTURE_GLOBAL_CONST')) {
            return FUTURE_GLOBAL_CONST;
        }

        return 0;
    }

    function guarded_namespaced(): int
    {
        if (\defined('App\FUTURE_APP_CONST')) {
            return FUTURE_APP_CONST;
        }

        return 0;
    }

    /**
     * @mago-expect analysis:unavailable-constant
     */
    function guard_of_the_global_name_does_not_cover_a_fully_qualified_other_name(): int
    {
        if (\defined('FUTURE_APP_CONST')) {
            return \App\FUTURE_APP_CONST;
        }

        return 0;
    }

    /**
     * @mago-expect analysis:unavailable-constant
     */
    function guard_of_the_short_name_does_not_cover_an_imported_constant(): int
    {
        if (\defined('FUTURE_LIB_CONST')) {
            return FUTURE_LIB_CONST;
        }

        return 0;
    }

    /**
     * @mago-expect analysis:unavailable-constant
     */
    function guard_of_a_relative_name_does_not_cover_a_qualified_constant(): int
    {
        if (\defined('Sub\FUTURE_SUB_CONST')) {
            return Sub\FUTURE_SUB_CONST;
        }

        return 0;
    }

    /**
     * @mago-expect analysis:unavailable-constant
     */
    function unguarded_global_fallback(): int
    {
        return FUTURE_GLOBAL_CONST;
    }

    /**
     * @mago-expect analysis:unavailable-constant
     */
    function unguarded_namespaced(): int
    {
        return FUTURE_APP_CONST;
    }
}
