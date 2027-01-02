<?php

declare(strict_types=1);

interface MultiCatchMarker extends Throwable {}

final class MarkedMultiCatchException extends RuntimeException implements MultiCatchMarker {}

/** @throws Exception */
function multi_catch_work(): void
{
    throw new MarkedMultiCatchException();
}

/** @throws Exception */
function member_caught_before(): void
{
    try {
        multi_catch_work();
    } catch (MultiCatchMarker) {
        echo 'marked';
        // @mago-expect analysis:dead-catch
    } catch (LogicException | MarkedMultiCatchException) {
        echo 'never marked';
    }
}

/** @throws Exception */
function members_not_caught_before(): void
{
    try {
        multi_catch_work();
    } catch (MarkedMultiCatchException) {
        echo 'marked';
    } catch (LogicException | MultiCatchMarker) {
        echo 'another marked one';
    }
}
