<?php

declare(strict_types=1);

final class Flags
{
    public const int FLAG_ERROR_FATAL = 1;
    public const int FLAG_ERROR_NOTICE = 2;
    public const int WARNING_ERROR = 4;
    public const int FLAG_INFO = 8;

    /**
     * @return self::*ERROR*
     */
    public static function error(): int
    {
        return self::FLAG_ERROR_NOTICE;
    }

    /**
     * @return self::*ERROR*
     */
    public static function trailingError(): int
    {
        return self::WARNING_ERROR;
    }

    /**
     * @return self::*ERROR*
     */
    public static function info(): int
    {
        return self::FLAG_INFO;
    }
}

/**
 * @param Flags::*ERROR* $flag
 *
 * @return 1|2|4
 */
function error_flag(int $flag): int
{
    return $flag;
}
