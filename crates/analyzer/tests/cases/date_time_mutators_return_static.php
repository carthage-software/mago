<?php

declare(strict_types=1);

final class DateTimeMutatorsDate extends DateTime
{
}

/**
 * @throws DateInvalidTimeZoneException
 */
function date_time_mutators_return_static(DateTimeMutatorsDate $date): DateTimeMutatorsDate
{
    return $date
        ->modify('+1 day')
        ->add(new DateInterval('P1D'))
        ->sub(new DateInterval('PT1H'))
        ->setTimezone(new DateTimeZone('UTC'))
        ->setTime(1, 2)
        ->setDate(2026, 12, 19)
        ->setISODate(2026, 51)
        ->setTimestamp(0);
}
