<?php

declare(strict_types=1);

/** @return non-empty-string */
function php85_vm_kind(): string
{
    return ZEND_VM_KIND;
}

function php85_socket_constants(): int
{
    return AF_PACKET + ETH_P_ALL + SO_BUSY_POLL + UDP_SEGMENT + IP_BINDANY + TCP_FUNCTION_BLK;
}
