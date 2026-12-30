// OmniPlay Big Screen UI — gamepad-first, zero dependencies.
// Talks to the Tauri shell when running inside the app, and falls
// back to a rich demo library when opened in a plain browser.

const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

const STORE_LABELS = {
  steam: "Steam",
  epic: "Epic Games",
  gog: "GOG",
  amazon: "Amazon Prime Gaming",
  itch: "itch.io",
  ea: "EA app",
  ubisoft: "Ubisoft Connect",
  xbox: "Xbox",
  battlenet: "Battle.net",
  manual: "Manual",
};

const STORE_COLORS = {
  steam: "#1b2838",
  epic: "#202020",
  gog: "#7b2cbf",
  amazon: "#00a8e1",
  itch: "#fa5c5c",
  ea: "#ff4747",
  ubisoft: "#0070ff",
  xbox: "#107c10",
  battlenet: "#00aeff",
  manual: "#6366f1",
};

// Monochrome store marks from Simple Icons; see docs/store-icons.md.
// Manual entries, generic emulation and Arc Games use neutral icons.
const STORE_SVGS = {
  steam: '<path d="M11.979 0C5.678 0 .511 4.86.022 11.037l6.432 2.658c.545-.371 1.203-.59 1.912-.59.063 0 .125.004.188.006l2.861-4.142V8.91c0-2.495 2.028-4.524 4.524-4.524 2.494 0 4.524 2.031 4.524 4.527s-2.03 4.525-4.524 4.525h-.105l-4.076 2.911c0 .052.004.105.004.159 0 1.875-1.515 3.396-3.39 3.396-1.635 0-3.016-1.173-3.331-2.727L.436 15.27C1.862 20.307 6.486 24 11.979 24c6.627 0 11.999-5.373 11.999-12S18.605 0 11.979 0zM7.54 18.21l-1.473-.61c.262.543.714.999 1.314 1.25 1.297.539 2.793-.076 3.332-1.375.263-.63.264-1.319.005-1.949s-.75-1.121-1.377-1.383c-.624-.26-1.29-.249-1.878-.03l1.523.63c.956.4 1.409 1.5 1.009 2.455-.397.957-1.497 1.41-2.454 1.012H7.54zm11.415-9.303c0-1.662-1.353-3.015-3.015-3.015-1.665 0-3.015 1.353-3.015 3.015 0 1.665 1.35 3.015 3.015 3.015 1.663 0 3.015-1.35 3.015-3.015zm-5.273-.005c0-1.252 1.013-2.266 2.265-2.266 1.249 0 2.266 1.014 2.266 2.266 0 1.251-1.017 2.265-2.266 2.265-1.253 0-2.265-1.014-2.265-2.265z"/>',
  epic: '<path d="M3.537 0C2.165 0 1.66.506 1.66 1.879V18.44a4.262 4.262 0 00.02.433c.031.3.037.59.316.92.027.033.311.245.311.245.153.075.258.13.43.2l8.335 3.491c.433.199.614.276.928.27h.002c.314.006.495-.071.928-.27l8.335-3.492c.172-.07.277-.124.43-.2 0 0 .284-.211.311-.243.28-.33.285-.621.316-.92a4.261 4.261 0 00.02-.434V1.879c0-1.373-.506-1.88-1.878-1.88zm13.366 3.11h.68c1.138 0 1.688.553 1.688 1.696v1.88h-1.374v-1.8c0-.369-.17-.54-.523-.54h-.235c-.367 0-.537.17-.537.539v5.81c0 .369.17.54.537.54h.262c.353 0 .523-.171.523-.54V8.619h1.373v2.143c0 1.144-.562 1.71-1.7 1.71h-.694c-1.138 0-1.7-.566-1.7-1.71V4.82c0-1.144.562-1.709 1.7-1.709zm-12.186.08h3.114v1.274H6.117v2.603h1.648v1.275H6.117v2.774h1.74v1.275h-3.14zm3.816 0h2.198c1.138 0 1.7.564 1.7 1.708v2.445c0 1.144-.562 1.71-1.7 1.71h-.799v3.338h-1.4zm4.53 0h1.4v9.201h-1.4zm-3.13 1.235v3.392h.575c.354 0 .523-.171.523-.54V4.965c0-.368-.17-.54-.523-.54zm-3.74 10.147a1.708 1.708 0 01.591.108 1.745 1.745 0 01.49.299l-.452.546a1.247 1.247 0 00-.308-.195.91.91 0 00-.363-.068.658.658 0 00-.28.06.703.703 0 00-.224.163.783.783 0 00-.151.243.799.799 0 00-.056.299v.008a.852.852 0 00.056.31.7.7 0 00.157.245.736.736 0 00.238.16.774.774 0 00.303.058.79.79 0 00.445-.116v-.339h-.548v-.565H7.37v1.255a2.019 2.019 0 01-.524.307 1.789 1.789 0 01-.683.123 1.642 1.642 0 01-.602-.107 1.46 1.46 0 01-.478-.3 1.371 1.371 0 01-.318-.455 1.438 1.438 0 01-.115-.58v-.008a1.426 1.426 0 01.113-.57 1.449 1.449 0 01.312-.46 1.418 1.418 0 01.474-.309 1.58 1.58 0 01.598-.111 1.708 1.708 0 01.045 0zm11.963.008a2.006 2.006 0 01.612.094 1.61 1.61 0 01.507.277l-.386.546a1.562 1.562 0 00-.39-.205 1.178 1.178 0 00-.388-.07.347.347 0 00-.208.052.154.154 0 00-.07.127v.008a.158.158 0 00.022.084.198.198 0 00.076.066.831.831 0 00.147.06c.062.02.14.04.236.061a3.389 3.389 0 01.43.122 1.292 1.292 0 01.328.17.678.678 0 01.207.24.739.739 0 01.071.337v.008a.865.865 0 01-.081.382.82.82 0 01-.229.285 1.032 1.032 0 01-.353.18 1.606 1.606 0 01-.46.061 2.16 2.16 0 01-.71-.116 1.718 1.718 0 01-.593-.346l.43-.514c.277.223.578.335.9.335a.457.457 0 00.236-.05.157.157 0 00.082-.142v-.008a.15.15 0 00-.02-.077.204.204 0 00-.073-.066.753.753 0 00-.143-.062 2.45 2.45 0 00-.233-.062 5.036 5.036 0 01-.413-.113 1.26 1.26 0 01-.331-.16.72.72 0 01-.222-.243.73.73 0 01-.082-.36v-.008a.863.863 0 01.074-.359.794.794 0 01.214-.283 1.007 1.007 0 01.34-.185 1.423 1.423 0 01.448-.066 2.006 2.006 0 01.025 0zm-9.358.025h.742l1.183 2.81h-.825l-.203-.499H8.623l-.198.498h-.81zm2.197.02h.814l.663 1.08.663-1.08h.814v2.79h-.766v-1.602l-.711 1.091h-.016l-.707-1.083v1.593h-.754zm3.469 0h2.235v.658h-1.473v.422h1.334v.61h-1.334v.442h1.493v.658h-2.255zm-5.3.897l-.315.793h.624zm-1.145 5.19h8.014l-4.09 1.348z"/>',
  gog: '<path d="M7.15 15.24H4.36a.4.4 0 0 0-.4.4v2c0 .21.18.4.4.4h2.8v1.32h-3.5c-.56 0-1.02-.46-1.02-1.03v-3.39c0-.56.46-1.02 1.03-1.02h3.48v1.32zM8.16 11.54c0 .58-.47 1.05-1.05 1.05H2.63v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4H4.39a.4.4 0 0 0-.41.4v2.02c0 .23.18.4.4.4H6v1.35H3.68c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04H7.1c.58 0 1.05.47 1.05 1.04v5.86zM21.36 19.36h-1.32v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.42c0-.56.46-1.02 1.03-1.02h5.61v5.44zM21.37 11.54c0 .58-.47 1.05-1.05 1.05h-4.48v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4h-2.03a.4.4 0 0 0-.4.4v2.02c0 .23.18.4.4.4h1.62v1.35H16.9c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04h3.43c.58 0 1.05.47 1.05 1.04v5.86zM13.72 4.64h-3.44c-.58 0-1.04.47-1.04 1.04v3.44c0 .58.46 1.04 1.04 1.04h3.44c.57 0 1.04-.46 1.04-1.04V5.68c0-.57-.47-1.04-1.04-1.04m-.3 1.75v2.02a.4.4 0 0 1-.4.4h-2.03a.4.4 0 0 1-.4-.4V6.4c0-.22.17-.4.4-.4H13c.23 0 .4.18.4.4zM12.63 13.92H9.24c-.57 0-1.03.46-1.03 1.02v3.39c0 .57.46 1.03 1.03 1.03h3.39c.57 0 1.03-.46 1.03-1.03v-3.39c0-.56-.46-1.02-1.03-1.02m-.3 1.72v2a.4.4 0 0 1-.4.4v-.01H9.94a.4.4 0 0 1-.4-.4v-1.99c0-.22.18-.4.4-.4h2c.22 0 .4.18.4.4zM23.49 1.1a1.74 1.74 0 0 0-1.24-.52H1.75A1.74 1.74 0 0 0 0 2.33v19.34a1.74 1.74 0 0 0 1.75 1.75h20.5A1.74 1.74 0 0 0 24 21.67V2.33c0-.48-.2-.92-.51-1.24m0 20.58a1.23 1.23 0 0 1-1.24 1.24H1.75A1.23 1.23 0 0 1 .5 21.67V2.33a1.23 1.23 0 0 1 1.24-1.24h20.5a1.24 1.24 0 0 1 1.24 1.24v19.34z"/>',
  amazon: '<path d="M.045 18.02c.072-.116.187-.124.348-.022 3.636 2.11 7.594 3.166 11.87 3.166 2.852 0 5.668-.533 8.447-1.595l.315-.14c.138-.06.234-.1.293-.13.226-.088.39-.046.525.13.12.174.09.336-.12.48-.256.19-.6.41-1.006.654-1.244.743-2.64 1.316-4.185 1.726a17.617 17.617 0 01-10.951-.577 17.88 17.88 0 01-5.43-3.35c-.1-.074-.151-.15-.151-.22 0-.047.021-.09.051-.13zm6.565-6.218c0-1.005.247-1.863.743-2.577.495-.71 1.17-1.25 2.04-1.615.796-.335 1.756-.575 2.912-.72.39-.046 1.033-.103 1.92-.174v-.37c0-.93-.105-1.558-.3-1.875-.302-.43-.78-.65-1.44-.65h-.182c-.48.046-.896.196-1.246.46-.35.27-.575.63-.675 1.096-.06.3-.206.465-.435.51l-2.52-.315c-.248-.06-.372-.18-.372-.39 0-.046.007-.09.022-.15.247-1.29.855-2.25 1.82-2.88.976-.616 2.1-.975 3.39-1.05h.54c1.65 0 2.957.434 3.888 1.29.135.15.27.3.405.48.12.165.224.314.283.45.075.134.15.33.195.57.06.254.105.42.135.51.03.104.062.3.076.615.01.313.02.493.02.553v5.28c0 .376.06.72.165 1.036.105.313.21.54.315.674l.51.674c.09.136.136.256.136.36 0 .12-.06.226-.18.314-1.2 1.05-1.86 1.62-1.963 1.71-.165.135-.375.15-.63.045a6.062 6.062 0 01-.526-.496l-.31-.347a9.391 9.391 0 01-.317-.42l-.3-.435c-.81.886-1.603 1.44-2.4 1.665-.494.15-1.093.227-1.83.227-1.11 0-2.04-.343-2.76-1.034-.72-.69-1.08-1.665-1.08-2.94l-.05-.076zm3.753-.438c0 .566.14 1.02.425 1.364.285.34.675.512 1.155.512.045 0 .106-.007.195-.02.09-.016.134-.023.166-.023.614-.16 1.08-.553 1.424-1.178.165-.28.285-.58.36-.91.09-.32.12-.59.135-.8.015-.195.015-.54.015-1.005v-.54c-.84 0-1.484.06-1.92.18-1.275.36-1.92 1.17-1.92 2.43l-.035-.02zm9.162 7.027c.03-.06.075-.11.132-.17.362-.243.714-.41 1.05-.5a8.094 8.094 0 011.612-.24c.14-.012.28 0 .41.03.65.06 1.05.168 1.172.33.063.09.099.228.099.39v.15c0 .51-.149 1.11-.424 1.8-.278.69-.664 1.248-1.156 1.68-.073.06-.14.09-.197.09-.03 0-.06 0-.09-.012-.09-.044-.107-.12-.064-.24.54-1.26.806-2.143.806-2.64 0-.15-.03-.27-.087-.344-.145-.166-.55-.257-1.224-.257-.243 0-.533.016-.87.046-.363.045-.7.09-1 .135-.09 0-.148-.014-.18-.044-.03-.03-.036-.047-.02-.077 0-.017.006-.03.02-.063v-.06z"/>',
  itch: '<path d="M3.13 1.338C2.08 1.96.02 4.328 0 4.95v1.03c0 1.303 1.22 2.45 2.325 2.45 1.33 0 2.436-1.102 2.436-2.41 0 1.308 1.07 2.41 2.4 2.41 1.328 0 2.362-1.102 2.362-2.41 0 1.308 1.137 2.41 2.466 2.41h.024c1.33 0 2.466-1.102 2.466-2.41 0 1.308 1.034 2.41 2.363 2.41 1.33 0 2.4-1.102 2.4-2.41 0 1.308 1.106 2.41 2.435 2.41C22.78 8.43 24 7.282 24 5.98V4.95c-.02-.62-2.082-2.99-3.13-3.612-3.253-.114-5.508-.134-8.87-.133-3.362 0-7.945.053-8.87.133zm6.376 6.477a2.74 2.74 0 0 1-.468.602c-.5.49-1.19.795-1.947.795a2.786 2.786 0 0 1-1.95-.795c-.182-.178-.32-.37-.446-.59-.127.222-.303.412-.486.59a2.788 2.788 0 0 1-1.95.795c-.092 0-.187-.025-.264-.052-.107 1.113-.152 2.176-.168 2.95v.005l-.006 1.167c.02 2.334-.23 7.564 1.03 8.85 1.952.454 5.545.662 9.15.663 3.605 0 7.198-.21 9.15-.664 1.26-1.284 1.01-6.514 1.03-8.848l-.006-1.167v-.004c-.016-.775-.06-1.838-.168-2.95-.077.026-.172.052-.263.052a2.788 2.788 0 0 1-1.95-.795c-.184-.178-.36-.368-.486-.59-.127.22-.265.412-.447.59a2.786 2.786 0 0 1-1.95.794c-.76 0-1.446-.303-1.948-.793a2.74 2.74 0 0 1-.468-.602 2.738 2.738 0 0 1-.463.602 2.787 2.787 0 0 1-1.95.794h-.16a2.787 2.787 0 0 1-1.95-.793 2.738 2.738 0 0 1-.464-.602zm-2.004 2.59v.002c.795.002 1.5 0 2.373.953.687-.072 1.406-.108 2.125-.107.72 0 1.438.035 2.125.107.873-.953 1.578-.95 2.372-.953.376 0 1.876 0 2.92 2.934l1.123 4.028c.832 2.995-.266 3.068-1.636 3.07-2.03-.075-3.156-1.55-3.156-3.025-1.124.184-2.436.276-3.748.277-1.312 0-2.624-.093-3.748-.277 0 1.475-1.125 2.95-3.156 3.026-1.37-.004-2.468-.077-1.636-3.072l1.122-4.027c1.045-2.934 2.545-2.934 2.92-2.934zM12 12.714c-.002.002-2.14 1.964-2.523 2.662l1.4-.056v1.22c0 .056.56.033 1.123.007.562.026 1.124.05 1.124-.008v-1.22l1.4.055C14.138 14.677 12 12.713 12 12.713z"/>',
  ea: '<path d="M16.635 6.162l-5.928 9.377H4.24l1.508-2.3h4.024l1.474-2.335H2.264L.79 13.239h2.156L0 17.84h12.072l4.563-7.259 1.652 2.66h-1.401l-1.473 2.299h4.347l1.473 2.3H24zm-11.461.107L3.7 8.604l9.52-.035 1.474-2.3z"/>',
  ubisoft: '<path d="M23.561 11.988C23.301-.304 6.954-4.89.656 6.634c.282.206.661.477.943.672a11.747 11.747 0 00-.976 3.067 11.885 11.885 0 00-.184 2.071C.439 18.818 5.621 24 12.005 24c6.385 0 11.556-5.17 11.556-11.556v-.455zm-20.27 2.06c-.152 1.246-.054 1.636-.054 1.788l-.282.098c-.108-.206-.37-.932-.488-1.908C2.163 10.308 4.7 6.96 8.57 6.33c3.544-.52 6.937 1.68 7.728 4.758l-.282.098c-.087-.087-.228-.336-.77-.878-4.281-4.281-11.002-2.32-11.956 3.74zm11.002 2.081a3.145 3.145 0 01-2.59 1.355 3.15 3.15 0 01-3.155-3.155 3.159 3.159 0 012.927-3.144c1.018-.043 1.972.51 2.416 1.398a2.58 2.58 0 01-.455 2.95c.293.205.575.4.856.595zm6.58.12c-1.669 3.782-5.106 5.766-8.77 5.712-7.034-.347-9.083-8.466-4.38-11.393l.207.206c-.076.108-.358.325-.791 1.182-.51 1.041-.672 2.081-.607 2.732.369 5.67 8.314 6.83 11.045 1.214C21.057 8.217 11.822.401 3.626 6.374l-.184-.184C5.599 2.808 9.816 1.3 13.837 2.309c6.147 1.55 9.453 7.956 7.035 13.94z"/>',
  xbox: '<path d="M4.102 21.033C6.211 22.881 8.977 24 12 24c3.026 0 5.789-1.119 7.902-2.967 1.877-1.912-4.316-8.709-7.902-11.417-3.582 2.708-9.779 9.505-7.898 11.417zm11.16-14.406c2.5 2.961 7.484 10.313 6.076 12.912C23.002 17.48 24 14.861 24 12.004c0-3.34-1.365-6.362-3.57-8.536 0 0-.027-.022-.082-.042-.063-.022-.152-.045-.281-.045-.592 0-1.985.434-4.805 3.246zM3.654 3.426c-.057.02-.082.041-.086.042C1.365 5.642 0 8.664 0 12.004c0 2.854.998 5.473 2.661 7.533-1.401-2.605 3.579-9.951 6.08-12.91-2.82-2.813-4.216-3.245-4.806-3.245-.131 0-.223.021-.281.046v-.002zM12 3.551S9.055 1.828 6.755 1.746c-.903-.033-1.454.295-1.521.339C7.379.646 9.659 0 11.984 0H12c2.334 0 4.605.646 6.766 2.085-.068-.046-.615-.372-1.52-.339C14.946 1.828 12 3.545 12 3.545v.006z"/>',
  battlenet: '<path d="M18.94 8.296C15.9 6.892 11.534 6 7.426 6.332c.206-1.36.714-2.308 1.548-2.508 1.148-.275 2.4.48 3.594 1.854.782.102 1.71.28 2.355.429C12.747 2.013 9.828-.282 7.607.565c-1.688.644-2.553 2.97-2.448 6.094-2.2.468-3.915 1.3-5.013 2.495-.056.065-.181.227-.137.305.034.058.146-.008.194-.04 1.274-.89 2.904-1.373 5.027-1.676.303 3.333 1.713 7.56 4.055 10.952-1.28.502-2.356.536-2.946-.087-.812-.856-.784-2.318-.19-4.04a26.764 26.764 0 0 1-.807-2.254c-2.459 3.934-2.986 7.61-1.143 9.11 1.402 1.14 3.847.725 6.502-.926 1.505 1.672 3.083 2.74 4.667 3.094.084.015.287.043.332-.034.034-.06-.08-.124-.131-.149-1.408-.657-2.64-1.828-3.964-3.515 2.735-1.929 5.691-5.263 7.457-8.988 1.076.86 1.64 1.773 1.398 2.595-.336 1.131-1.615 1.84-3.403 2.185a27.697 27.697 0 0 1-1.548 1.826c4.634.16 8.08-1.22 8.458-3.565.286-1.786-1.295-3.696-4.053-5.17.696-2.139.832-4.04.346-5.588-.029-.08-.106-.27-.196-.27-.068 0-.067.13-.063.187.135 1.547-.263 3.2-1.062 5.19zm-8.533 9.869c-1.96-3.145-3.09-6.849-3.082-10.594 3.702-.124 7.474.748 10.714 2.627-1.743 3.269-4.385 6.1-7.633 7.966h.001z"/>',
  manual: '<path transform="translate(-2.4 -2.1) scale(1.2)" d="M6.5 6h11A4.5 4.5 0 0 1 22 10.5v2.2a4.8 4.8 0 0 1-4.8 4.8c-1.5 0-2.8-.7-3.7-1.8h-3c-.9 1.1-2.2 1.8-3.7 1.8A4.8 4.8 0 0 1 2 12.7v-2.2A4.5 4.5 0 0 1 6.5 6zm.5 3.5v2H5v1.5h2v2h1.5v-2h2V11.5h-2v-2H7zm9.5.8a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2zm2.2 2.2a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2z"/>',
  emulation: '<path fill-rule="evenodd" d="M6 2h14a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6l4-4zm1 3v9h11V5H7zm-1 12v2h2v-2H6zm5 0v2h2v-2h-2zm5 0v2h2v-2h-2z"/>',
  humble: '<path d="M17.895 19.341c-3.384 0 1.826-19.186 1.826-19.186L16.233.151s-1.427 4.515-2.37 9.533h-3.005c.078-1.032.116-2.076.099-3.114-.135-8.26-4.974-6.73-7.14-4.835C1.758 3.538.033 6.962 0 9.6c.328-.016 1.624-.022 1.624-.022S2.702 4.66 6.086 4.66c3.385 0-1.834 19.187-1.834 19.187l3.49.002s1.803-5.136 2.7-10.872l2.87-.017c-.167 1.485-.22 3.124-.196 4.646.136 8.26 4.956 6.488 7.122 4.593 2.166-1.896 3.782-5.9 3.762-7.822.002-.002-1.645.013-1.665.013.006.152-1.056 4.951-4.44 4.951z"/>',
  arc: '<path fill-rule="evenodd" d="M10.1 3h3.8L21 21h-4.3l-1.5-4.3H8.8L7.3 21H3L10.1 3zm1.9 4.7-1.9 5.8h3.8L12 7.7z"/>',
  riot: '<path d="M13.458.86 0 7.093l3.353 12.761 2.552-.313-.701-8.024.838-.373 1.447 8.202 4.361-.535-.775-8.857.83-.37 1.591 9.025 4.412-.542-.849-9.708.84-.374 1.74 9.87L24 17.318V3.5Zm.316 19.356.222 1.256L24 23.14v-4.18l-10.22 1.256Z"/>',
  rockstar: '<path d="M5.971 6.816h3.241c1.469 0 2.741-.448 2.741-2.084 0-1.3-1.117-1.576-2.19-1.576H6.748l-.777 3.66Zm12.834 8.753h5.168l-4.664 3.228.755 5.087-4.041-3.07L10.599 24l2.536-5.392s-2.95-3.075-2.947-3.075c-.198-.262-.265-.936-.265-1.226 0-.367.024-.739.049-1.134.028-.451.058-.933.058-1.476 0-1.338-.59-2.038-2.036-2.038H5.283l-1.18 5.525H.026L3.269 0h7.672c2.852 0 5.027.702 5.027 3.936 0 2.276-1.12 3.894-3.592 4.233v.045c1.162.276 1.598 1.062 1.598 2.527 0 .585-.018 1.098-.034 1.581-.015.428-.03.834-.03 1.243 0 .525.137 1.382.48 1.968h.567l3.028-5.06.82 5.096Zm-1.233-2.948-2.187 3.654h-3.457l2.103 2.189-1.73 3.672 3.777-2.218 2.976 2.263-.553-3.731 3.093-2.139h-3.43l-.592-3.69Z"/>',
  heroic: '<path d="M11.999 0 11.997 0a.891.891 0 0 0-.36.075C8.964 1.253 6.29 2.434 3.618 3.613A.893.893 0 0 0 3.1 4.619l3.146 14.646c.043.197.15.375.307.504l4.88 4.027a.895.895 0 0 0 1.131.006l5-4.031a.895.895 0 0 0 .315-.516L20.9 4.614a.895.895 0 0 0-.515-1L12.358.074A.892.892 0 0 0 12 0zm0 .35v.003c.114 0 .228.023.334.07l7.42 3.27a.827.827 0 0 1 .476.924l-2.793 13.535a.83.83 0 0 1-.289.478l-4.623 3.725a.826.826 0 0 1-1.045-.006l-4.513-3.723a.829.829 0 0 1-.281-.465L3.775 4.622a.83.83 0 0 1 .476-.931L11.665.42a.832.832 0 0 1 .334-.07zm-.045 1.954L10.28 5.202h-.002l1.211 11.301.512.409.512-.409 1.117-11.3zM9.003 16.261l-.584 1.068.584 1.07 2.295-.38.47-.69-.47-.671zm5.996 0-2.295.397-.47.671.47.69 2.295.38.584-1.07zm-2.998 1.488-.51.444-.281 2.168.789.55.793-.55-.295-2.168z"/>',
  geforcenow: '<path d="M8.948 8.798v-1.43a6.7 6.7 0 0 1 .424-.018c3.922-.124 6.493 3.374 6.493 3.374s-2.774 3.851-5.75 3.851c-.398 0-.787-.062-1.158-.185v-4.346c1.528.185 1.837.857 2.747 2.385l2.04-1.714s-1.492-1.952-4-1.952a6.016 6.016 0 0 0-.796.035m0-4.735v2.138l.424-.027c5.45-.185 9.01 4.47 9.01 4.47s-4.08 4.964-8.33 4.964c-.37 0-.733-.035-1.095-.097v1.325c.3.035.61.062.91.062 3.957 0 6.82-2.023 9.593-4.408.459.371 2.34 1.263 2.73 1.652-2.633 2.208-8.772 3.984-12.253 3.984-.335 0-.653-.018-.971-.053v1.864H24V4.063zm0 10.326v1.131c-3.657-.654-4.673-4.46-4.673-4.46s1.758-1.944 4.673-2.262v1.237H8.94c-1.528-.186-2.73 1.245-2.73 1.245s.68 2.412 2.739 3.11M2.456 10.9s2.164-3.197 6.5-3.533V6.201C4.153 6.59 0 10.653 0 10.653s2.35 6.802 8.948 7.42v-1.237c-4.84-.6-6.492-5.936-6.492-5.936z"/>',
  microsoft: '<path d="M0 0v11.408h11.408V0zm12.594 0v11.408H24V0zM0 12.594V24h11.408V12.594zm12.594 0V24H24V12.594z"/>',
  amazongames: '<path d="M3.8457 11.1425c.09-.303.082-.685.082-1.078V7.2513c0-.135.033-.52-.02-.6-.054-.08-.26-.062-.404-.062-.412 0-.595-.057-.632.336l-.016.01c-.323-.247-.63-.482-1.223-.47l-.197.015a1.875 1.875 0 0 0-.3361.082 1.622 1.622 0 0 0-.886.89 3.0171 3.0171 0 0 0-.171.607 1.967 1.967 0 0 0-.031.62c.03.195.012.365.05.535.145.609.43 1.083.955 1.31a1.665 1.665 0 0 0 .917.114 1.73 1.73 0 0 0 .59-.22l.223-.164h.005a1.857 1.857 0 0 1-.01.556c-.091.526-.246.704-.771.797a1.483 1.483 0 0 1-.446.011l-.435-.057-.638-.154a.14.14 0 0 0-.103.088 3.3121 3.3121 0 0 0 .02.6431c.073.122.31.17.457.218.494.157 1.292.233 1.828.047.613-.211 1-.624 1.192-1.261zm-1.09-3.0421v1.445a1.255 1.255 0 0 1-.356.176c-.872.274-1.2021-.34-1.2021-1.144a2.087 2.087 0 0 1 .093-.731c.077-.198.195-.371.39-.45.068-.03.152-.022.227-.053a1.745 1.745 0 0 1 .642.1l.193.09c.047.083.014.438.014.567zm3.509 2.756a2.114 2.114 0 0 0 .689-.265l.2741-.202c.07.092.043.231.134.301.092.07.798.096.865 0 .068-.095.037-.302.037-.446v-1.848c0-.36.027-.763-.057-1.046-.197-.667-.76-.896-1.632-.887l-.466.03a5.1102 5.1102 0 0 0-.788.172c-.112.039-.283.068-.33.17-.045.104-.036.647.026.69.093.063.536-.083.66-.11.357-.077 1.173-.156 1.372.1.144.184.12.544.116.876-.082.02-.224-.035-.31-.052l-.394-.041a1.483 1.483 0 0 0-.435.015c-.676.116-1.154.373-1.31 1-.243.963.592 1.746 1.549 1.544Zm-.197-1.786c.098-.058.22-.042.342-.09.276 0 .509.043.7401.053.043.093.013.563.01.705-.196.261-.988.521-1.257.15-.194-.275-.064-.684.165-.818Zm3.1752 1.318c0 .144-.018.287.072.342.05.03.172.016.247.016.173 0 .765.036.83-.047.082-.103.035-.645.035-.834v-2.261a1.594 1.594 0 0 1 .503-.187c.279-.065.648-.066.787.12.123.164.104.457.104.745v1.565c0 .213-.048.807.072.881.074.045.412.016.528.016.117 0 .457.028.53-.026.097-.074.056-.6.056-.788q0-1.164.005-2.331c.04-.065.202-.092.28-.12.3421-.12.8751-.2 1.0411.135.082.173.057.488.057.742v1.552c0 .185-.041.687.036.788.046.059.151.047.254.047.155 0 .77.027.84-.026.102-.078.061-.39.061-.565v-1.61c0-.68.053-1.298-.247-1.685-.537-.7-1.953-.325-2.472.12h-.02c-.199-.334-.54-.522-1.081-.514l-.218.016a2.49 2.49 0 0 0-.435.098 3.3441 3.3441 0 0 0-.5231.247l-.254.156c-.092-.111-.036-.292-.165-.368-.05-.03-.714-.038-.807-.015a.165.165 0 0 0-.088.057c-.055.082-.027.625-.027.782zm7.9362.175c.51.32 1.426.389 2.15.208.182-.045.5371-.11.6001-.259a3.9771 3.9771 0 0 0 .01-.622.15.15 0 0 0-.066-.077c-.065-.028-.165.02-.228.036l-.534.098a1.95 1.95 0 0 1-.59.022 3.2441 3.2441 0 0 1-.412-.058c-.406-.123-.675-.425-.68-.943.097-.043.413-.01.544-.01h1.32c.19 0 .493.04.61-.047.155-.116.144-.894.093-1.144-.17-.85-.682-1.318-1.71-1.3l-.124.005-.373.05c-.4.102-.746.287-.968.566a2.117 2.117 0 0 0-.3061.494c-.203.482-.259 1.353-.087 1.93.138.46.381.818.751 1.049zm.305-2.682c.093-.268.247-.463.518-.55l.232-.044c.615-.005.784.313.777.928-.083.038-.35.01-.467.01h-1.117c-.034-.086.03-.27.057-.347zm6.3982 1.087c-.247-.428-.784-.595-1.264-.792-.227-.094-.6-.172-.653-.435-.113-.564 1.045-.4 1.388-.316.096.023.317.11.378.03s.032-.27.032-.393c0-.101.013-.23-.027-.295-.059-.1-.215-.128-.336-.165a3.0161 3.0161 0 0 0-.964-.14l-.296.022a2.396 2.396 0 0 0-.538.144 1.223 1.223 0 0 0-.659.642c-.184.455-.01 1.058.265 1.28.33.266.777.417 1.2.59.215.088.458.138.504.394.122.697-1.196.444-1.59.342-.083-.022-.343-.11-.413-.072-.094.053-.057.317-.057.46 0 .083-.012.2.021.254.1.165.645.269.886.317.956.19 1.806-.134 2.113-.736.154-.291.182-.834.01-1.133zm-3.357 4.0871-.18.01a3.0931 3.0931 0 0 0-.5241.058 3.6181 3.6181 0 0 0-1.114.39c-.083.05-.412.211-.352.361.047.12.524.02.678.01.305-.02.454-.047.742-.046h.528a2.958 2.958 0 0 1 .472.03.702.702 0 0 1 .284.136c.12.103.098.452.057.616a11.4804 11.4804 0 0 1-.476 1.5541c-.034.082-.3.602-.005.54.133-.03.404-.33.487-.43.412-.528.672-1.134.865-1.896.045-.178.147-.874.046-1.036-.165-.269-1.037-.306-1.508-.297zm-.6431 1.483-.472.207-.78.2951c-.697.27-1.47.446-2.2451.638l-.907.17-1.067.14-.342.026c-.136.03-.297.012-.4501.036a6.8722 6.8722 0 0 1-1.02.042l-.772.005-.555-.02-.357-.02c-.082-.017-.18-.006-.27-.022l-1.0821-.119c-.32-.06-.665-.082-.97-.165l-.253-.042-.9411-.21c-.673-.21-1.341-.375-1.97-.617-.696-.27-1.4241-.564-2.0401-.928l-.61-.352c-.112-.066-.202-.164-.38-.164-.131.065-.171.15-.081.305a1.049 1.049 0 0 0 .238.233l.28.26c.404.32.81.65 1.248.937.38.247.783.457 1.18.69l.597.284c.34.15.694.305 1.05.445l.9181.305c.495.165 1.033.248 1.566.38l1.1241.163.362.027.612.046h.222a2.504 2.504 0 0 0 .653.006l.233-.006.285-.005.9741-.077c.437-.098.897-.083 1.31-.208l.954-.232a16.0985 16.0985 0 0 0 1.6731-.586 11.8764 11.8764 0 0 0 1.9471-1.036c.211-.142.51-.247.565-.544.047-.25-.21-.347-.427-.287z"/>',
  amazonluna: '<path d="M21.757 15.4031a4.5796 4.5796 0 0 0-.8157-.3675h-.0038c-.0431-.015-.0863-.0244-.1294-.0375-.5081-.1556-2.4-.8494-3.4782-2.8126v.002l-1.9256-3.334c-.81-1.4212-.6732-3.6844-.585-4.5413a4.519 4.519 0 0 0 .0393-.3244.2659.2659 0 0 0 .0038-.0206h-.0019c.0056-.077.0113-.152.0113-.2307-.002-1.9388-1.5732-3.512-3.512-3.512s-3.512 1.5732-3.512 3.512c0 .0769.0075.1538.0113.2307h-.0038s.0019.0168.0056.045c.0075.09.0188.1762.032.2643.09.8363.2455 3.1876-.6057 4.624h.0018l-2.7582 4.7757v-.0037l-.0318.0581-.2588.45c-.0206.0375-.0356.0769-.0562.1144-.285.4931-.72 1.2057-1.1982 1.8507-.3994.54-1.0238 1.0725-1.637 1.4325l.0076.002c-.0563.028-.1144.0524-.1688.0862a2.3952 2.3952 0 0 0-.8625.8737c-.6694 1.1588-.2719 2.642.8869 3.3114.6056.3506 1.2975.4012 1.9182.2119l-.0038.0056c1.0688-.3732 2.237-.7014 2.8351-.8382 1.0032-.2288 2.4882-.285 3.332-.2963h.96c4.2845.0412 6.4558 1.8582 6.4558 1.8582l.0038-.0038c.1744.1387.3544.27.5531.3844 2.1451 1.2394 4.8902.5043 6.1277-1.6426 1.245-2.145.51-4.8901-1.637-6.1277zm-5.0308 2.267c-.4482.7743-1.0857 1.1568-2.1432 1.2375-1.0575.0806-1.2863.1425-3.2232.1425-1.937 0-2.2295-.06-3.2232-.1425-.992-.0825-1.695-.4632-2.1432-1.2376-.4482-.7744-.4107-1.6594 0-2.475.4106-.8157.6731-1.4457 1.4363-2.7676.7631-1.322 1.0669-1.8226 1.785-2.8145.72-.9919 1.2488-1.2375 2.1432-1.2375.8944 0 1.4644.3319 2.1432 1.2375.6788.9057.8719 1.2563 1.7138 2.7151s1.0556 1.952 1.5075 2.867c.4557.915.45 1.7006.0038 2.475z"/>',
  retroarch: '<path d="M6.84 5.76L8.4 7.68H5.28l-.72 2.88H2.64l.72-2.88H1.44L0 13.44h3.84l-.48 1.92h3.36L4.2 18.24h2.82l2.34-2.88h5.28l2.34 2.88h2.82l-2.52-2.88h3.36l-.48-1.92H24l-1.44-5.76h-1.92l.72 2.88h-1.92l-.72-2.88H15.6l1.56-1.92h-2.04l-1.68 1.92h-2.88L8.88 5.76zm.24 3.84H9v1.92H7.08zm7.925 0h1.92v1.92h-1.92Z"/>',
  lutris: '<path d="m21.231 18.89.001-.002c-1.293 3.243-5.218 5.232-9.447 5.105C5.3 23.993 0 18.48 0 11.906S5.276.001 11.785.001c1.793 0 3.493.406 5.015 1.13.081-.177.271-.544.451-.557.238-.017.374.137.526.309.154.172.46.429.46.429s1.393-.481 2.955.377c1.563.858 1.783 1.116 2.09 1.716.152.301.195.829.2 1.282a.796.796 0 0 0-.07-.003c-.496 0-.96.455-.96 1.08 0 .263.082.496.215.678l-.01.007a1.505 1.505 0 0 0-.132.01 18.704 18.704 0 0 0-.389-.142 2.53 2.53 0 0 1-.82-.472 1.402 1.402 0 0 0-1.196-2.112c-.383 0-.73.156-.982.41-.472-.271-1.174-.482-2.527-.565l-.407-.011c-2.282.012-3.611.279-5.979 1.301-.603.283-1.206.615-1.785 1.001-.423.3-.639.67-.709 1.137a1.326 1.326 0 0 0 1.23 1.373h.042c1.27.06 2.039 1.99 2.063 2.497.004.05.004.023.003.08-.032.727-.37 1.267-1.088 1.246a1.231 1.231 0 0 1-.976-.494c-.063-.077-.103-.172-.159-.254-.666-1.081-1.732-1.36-2.771-1.523-.438-.068-1.073-.122-1.31.25a8.28 8.28 0 0 0-.577 3.063c-.02 5.036 4.041 9.118 9.026 9.118 2.575 0 5.349-.952 6.993-2.7l-.035.03c-1.772 1.473-4.66 1.941-6.027 1.941-4.302 0-7.818-3.232-7.818-7.578 0-1.276.288-2.396.814-3.36.495.183.947.483 1.28 1.022a.24.24 0 0 0 .013.021c.064.092.111.197.182.284.424.524.881.658 1.342.68h.01c.43.013.768-.12 1.024-.342.347-.3.55-.79.577-1.382v-.014c.002-.085 0-.053-.004-.112-.024-.376-.333-1.318-.906-2.027-.266-.331-.587-.607-.95-.774l.12-.074c.756-.457 2.364-.977 4.592-.638 1.13.173 2.055.419 3.483.879 1.657.534 2.579 1.279 3.854 1.427.15.017.301.018.45.003.41 1.129.634 2.35.634 3.621 0 2.068-.59 3.995-1.611 5.62zm1.947-12.274s-.115.201-.364.322c-.103.05-.282-.075-.45.1-.359.726.516 1.332.923 1.315.408-.017.73-.432.712-.793-.017-.558-.82-.944-.82-.944zm.234-1.432c.255 0 .462.26.462.58 0 .32-.207.58-.462.58-.254 0-.46-.26-.46-.58 0-.32.206-.58.46-.58zm-3.292-.951c.492 0 .89.403.89.9a.895.895 0 0 1-.89.898.895.895 0 0 1-.89-.899c0-.496.399-.899.89-.899z"/>',
};

const EXTRA_STORE_LOGO_LABELS = {
  emulation: "Emulation",
  humble: "Humble Bundle",
  arc: "Arc Games",
  riot: "Riot Games",
  rockstar: "Rockstar Games",
  heroic: "Heroic Games Launcher",
  geforcenow: "GeForce NOW",
  microsoft: "Microsoft Store",
  amazongames: "Amazon Games",
  amazonluna: "Amazon Luna",
  retroarch: "RetroArch",
  lutris: "Lutris",
};

const STORE_LOGO_ALIASES = {
  epicgames: "epic",
  legendary: "epic",
  gogcom: "gog",
  gogdotcom: "gog",
  primegaming: "amazon",
  amazonprimegaming: "amazon",
  amazonprime: "amazon",
  luna: "amazonluna",
  itchdotio: "itch",
  eaapp: "ea",
  origin: "ea",
  ubisoftconnect: "ubisoft",
  uplay: "ubisoft",
  xboxcloud: "xbox",
  xboxcloudgaming: "xbox",
  xcloud: "xbox",
  microsoftstore: "microsoft",
  battledotnet: "battlenet",
  humblebundle: "humble",
  arcgames: "arc",
  riotgames: "riot",
  rockstargames: "rockstar",
  heroicgameslauncher: "heroic",
  nvidia: "geforcenow",
  rom: "emulation",
  roms: "emulation",
  custom: "manual",
};

function storeLogoId(id) {
  const own = (obj, key) => Object.prototype.hasOwnProperty.call(obj, key);
  const raw = String(id ?? "").toLowerCase().trim();
  if (own(STORE_SVGS, raw)) return raw;
  const normalized = raw.replace(/[^a-z0-9]/g, "");
  if (own(STORE_SVGS, normalized)) return normalized;
  if (own(STORE_LOGO_ALIASES, normalized)) return STORE_LOGO_ALIASES[normalized];
  return raw ? "" : "manual";
}

function storeLogoName(id) {
  const key = storeLogoId(id);
  const own = (obj, k) => Object.prototype.hasOwnProperty.call(obj, k);
  if (own(STORE_LABELS, key)) return STORE_LABELS[key];
  if (own(EXTRA_STORE_LOGO_LABELS, key)) return EXTRA_STORE_LOGO_LABELS[key];
  return String(id ?? "");
}

function storeLogoSvg(id, decorative = false) {
  const key = storeLogoId(id);
  const name = storeLogoName(id);
  const esc = (value) => String(value).replace(/&/g, "&amp;").replace(/</g, "&lt;")
    .replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  let content = key ? STORE_SVGS[key] : "";
  if (!content) {
    const letter = esc((Array.from(name.trim())[0] || "?").toUpperCase());
    content = '<text x="12" y="18" text-anchor="middle" font-family="Arial, sans-serif" font-size="18" font-weight="700">' + letter + '</text>';
  }
  const access = decorative ? 'aria-hidden="true"' : 'role="img" aria-label="' + esc(name) + '"';
  return '<svg class="store-brand-icon" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" preserveAspectRatio="xMidYMid meet" fill="currentColor" stroke="none" focusable="false" ' + access + '><title>' + esc(name) + '</title>' + content + '</svg>';
}

// Darken bright store colors so white marks remain legible on every badge.
function storeBadgeBackground(color) {
  const c = typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color) ? color : "#4f46e5";
  const rgb = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
  const linear = (v) => {
    const x = v / 255;
    return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
  };
  let out = rgb;
  for (let mix = 0; mix <= 10; mix++) {
    out = rgb.map((v, i) => Math.round(v * (1 - mix / 10) + [12, 15, 22][i] * (mix / 10)));
    const luminance = 0.2126 * linear(out[0]) + 0.7152 * linear(out[1]) + 0.0722 * linear(out[2]);
    if (1.05 / (luminance + 0.05) >= 5.5) break;
  }
  return "#" + out.map((v) => v.toString(16).padStart(2, "0")).join("");
}

const I18N = {
  en: {
    nav_home: "Home", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Add", nav_updates: "Updates",
    nav_advanced: "Advanced", nav_settings: "Settings", nav_screen: "Screen", nav_minimize: "Minimize", nav_quit: "Quit",
    btn_add_game: "Add a game", btn_close: "Close", btn_save: "Save", btn_rescan: "Rescan all stores",
    tab_home: "Home", tab_all: "All", tab_installed: "Installed", tab_favorites: "Favorites", tab_unplayed: "Unplayed",
    all_stores: "All stores", search_ph: "Search games…",
    row_continue: "Continue playing", row_favorites: "Favorites", row_ready: "Ready to install", row_library: "Your library", row_stores: "Stores",
    state_installed: "Installed", state_not_installed: "Not installed", state_cloud: "Cloud",
    state_ready_play: "Ready to play", state_ready_install: "Ready to install",
    btn_play: "▶ Play", btn_install: "⬇ Install", btn_cancel_dl: "✕ Cancel download", btn_downloading: "Downloading",
    btn_fav: "☆ Favorite", btn_favorited: "★ Favorited", btn_game_settings: "Game settings", btn_open: "Open",
    stores_title: "Stores & accounts", stores_intro: "Connect once in-app — engines install automatically, games download and launch right from OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Games download and install directly inside OmniPlay — no external client windows.",
    manual_title: "Add a game manually", manual_sub: "Browse for any executable — or drag & drop a game right onto OmniPlay.",
    empty_title: "Your library is ready", empty_sub: "Connect Steam, Epic Games, GOG, Amazon Prime Gaming or itch.io — or add any game on your drive.",
    empty_cta: "Connect a store or add a game",
    foot_play: "Play", foot_back: "Back", foot_fav: "Favorite", foot_opts: "Game settings", foot_nav: "Navigate with D-pad, left stick or arrow keys",
    gm_title: "⚡ Gaming Mode", gm_sub: "Boost performance & pause background bloat while playing.", gm_status_label: "Status",
    gm_enable: "Enable", gm_disable: "Disable", gm_ram: "RAM", gm_battery: "Battery", gm_disk: "Disk",
    gm_detected_apps: "Running background apps", gm_detected_hint: "Check apps you want OmniPlay to pause automatically while Gaming Mode is active.",
    gm_no_apps: "No heavy background apps detected right now.", gm_rules: "Performance rules",
    gm_auto: "Auto-enable when launching a game", gm_power: "High Performance power plan", gm_sleep: "Prevent sleep & screen lock",
    gm_surprise: "Surprise Me!", gm_no_game: "No game running", gm_playing: "Playing:",
    launch_failed: "Failed to launch", game_closed: "closed.", played_suffix: "played", stores_word: "stores",
    set_general: "General", set_appearance: "Appearance", set_library: "Library", set_controller: "Controller", set_about: "About",
    set_language: "Language", set_language_hint: "Interface language. Game titles stay as the stores name them.",
    hub_sub: "Emulators, Recomp Launcher, Storage cleanup, Universal Save Sync, and Moonlight / Wake-on-LAN.",
    hub_emulators: "Emulators & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Storage & Cleanup",
    hub_savesync: "Save Sync", hub_streaming: "Streaming & WoL",
  },
  fr: {
    nav_home: "Accueil", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Télécharg.", nav_hub: "Console Hub", nav_add: "Ajouter", nav_updates: "Mises à jour",
    nav_advanced: "Avancé", nav_settings: "Paramètres", nav_screen: "Écran", nav_minimize: "Réduire", nav_quit: "Quitter",
    btn_add_game: "Ajouter un jeu", btn_close: "Fermer", btn_save: "Enregistrer", btn_rescan: "Actualiser les stores",
    tab_home: "Accueil", tab_all: "Tous", tab_installed: "Installés", tab_favorites: "Favoris", tab_unplayed: "Non joués",
    all_stores: "Tous les stores", search_ph: "Rechercher un jeu…",
    row_continue: "Reprendre", row_favorites: "Favoris", row_ready: "Prêts à installer", row_library: "Votre bibliothèque", row_stores: "Stores",
    state_installed: "Installé", state_not_installed: "Non installé", state_cloud: "Cloud",
    state_ready_play: "Prêt à jouer", state_ready_install: "Prêt à installer",
    btn_play: "▶ Jouer", btn_install: "⬇ Installer", btn_cancel_dl: "✕ Annuler", btn_downloading: "Téléchargement",
    btn_fav: "☆ Favori", btn_favorited: "★ Favori", btn_game_settings: "Options du jeu", btn_open: "Ouvrir",
    stores_title: "Stores & comptes", stores_intro: "Connectez-vous une fois dans l'app — les moteurs s'installent seuls, vos jeux se téléchargent et se lancent ici.",
    downloads_title: "Téléchargements", downloads_sub: "Les jeux se téléchargent et s'installent directement dans OmniPlay, sans ouvrir d'autre client.",
    manual_title: "Ajouter un jeu manuellement", manual_sub: "Parcourez votre disque pour choisir un exécutable — ou glissez-déposez un jeu sur OmniPlay.",
    empty_title: "Votre bibliothèque est prête", empty_sub: "Connectez Steam, Epic Games, GOG, Amazon Prime Gaming ou itch.io — ou ajoutez un jeu sur votre disque.",
    empty_cta: "Connecter un store ou ajouter un jeu",
    foot_play: "Jouer", foot_back: "Retour", foot_fav: "Favori", foot_opts: "Options du jeu", foot_nav: "Naviguez au D-pad, stick gauche ou flèches",
    gm_title: "⚡ Mode Gaming", gm_sub: "Améliore les performances et met en pause les applications lourdes en arrière-plan.", gm_status_label: "État",
    gm_enable: "Activer", gm_disable: "Désactiver", gm_ram: "RAM", gm_battery: "Batterie", gm_disk: "Disque",
    gm_detected_apps: "Applications actives en arrière-plan", gm_detected_hint: "Cochez les applications à mettre en pause automatiquement quand le Mode Gaming s'active.",
    gm_no_apps: "Aucune application lourde détectée en arrière-plan.", gm_rules: "Règles de performance",
    gm_auto: "Activer automatiquement au lancement d'un jeu", gm_power: "Profil d'alimentation Haute Performance", gm_sleep: "Empêcher la mise en veille et le verrouillage",
    gm_surprise: "Jeu au hasard", gm_no_game: "Aucun jeu en cours", gm_playing: "En jeu :",
    launch_failed: "Échec du lancement de", game_closed: "fermé.", played_suffix: "de jeu", stores_word: "stores",
    set_general: "Général", set_appearance: "Apparence", set_library: "Bibliothèque", set_controller: "Manette", set_about: "À propos",
    set_language: "Langue", set_language_hint: "Langue de l'interface. Les titres des jeux restent ceux des stores.",
    hub_sub: "Émulateurs, Recomp Launcher, Stockage, Sauvegardes universelles et Moonlight / Wake-on-LAN.",
    hub_emulators: "Émulateurs & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Stockage & Nettoyage",
    hub_savesync: "Sauvegardes", hub_streaming: "Streaming & WoL",
  },
  es: {
    nav_home: "Inicio", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Tiendas",
    nav_downloads: "Descargas", nav_hub: "Centro Consola", nav_add: "Añadir", nav_updates: "Actualiz.",
    nav_advanced: "Avanzado", nav_settings: "Ajustes", nav_screen: "Pantalla", nav_minimize: "Minimizar", nav_quit: "Salir",
    btn_add_game: "Añadir juego", btn_close: "Cerrar", btn_save: "Guardar", btn_rescan: "Actualizar tiendas",
    tab_home: "Inicio", tab_all: "Todos", tab_installed: "Instalados", tab_favorites: "Favoritos", tab_unplayed: "Sin jugar",
    all_stores: "Todas las tiendas", search_ph: "Buscar juegos…",
    row_continue: "Seguir jugando", row_favorites: "Favoritos", row_ready: "Listos para instalar", row_library: "Tu biblioteca", row_stores: "Tiendas",
    state_installed: "Instalado", state_not_installed: "No instalado", state_cloud: "Nube",
    state_ready_play: "Listo para jugar", state_ready_install: "Listo para instalar",
    btn_play: "▶ Jugar", btn_install: "⬇ Instalar", btn_cancel_dl: "✕ Cancelar", btn_downloading: "Descargando",
    btn_fav: "☆ Favorito", btn_favorited: "★ Favorito", btn_game_settings: "Opciones", btn_open: "Abrir",
    stores_title: "Tiendas y cuentas", stores_intro: "Conéctate una vez en la app — descarga y juega directamente desde OmniPlay.",
    downloads_title: "Descargas", downloads_sub: "Los juegos se descargan e instalan dentro de OmniPlay.",
    manual_title: "Añadir juego manualmente", manual_sub: "Busca cualquier ejecutable o arrastra un juego sobre OmniPlay.",
    empty_title: "Tu biblioteca está lista", empty_sub: "Conecta Steam, Epic Games, GOG, Amazon o itch.io, o añade un juego local.",
    empty_cta: "Conectar tienda o añadir juego",
    foot_play: "Jugar", foot_back: "Atrás", foot_fav: "Favorito", foot_opts: "Opciones", foot_nav: "Navega con D-pad, stick o flechas",
    gm_title: "⚡ Modo Gaming", gm_sub: "Mejora el rendimiento y pausa apps pesadas en segundo plano.", gm_status_label: "Estado",
    gm_enable: "Activar", gm_disable: "Desactivar", gm_ram: "RAM", gm_battery: "Batería", gm_disk: "Disco",
    gm_detected_apps: "Apps en segundo plano", gm_detected_hint: "Marca las apps a pausar cuando el Modo Gaming esté activo.",
    gm_no_apps: "No se detectaron apps pesadas.", gm_rules: "Reglas de rendimiento",
    gm_auto: "Activar automáticamente al iniciar un juego", gm_power: "Plan de Alto Rendimiento", gm_sleep: "Evitar suspensión y bloqueo",
    gm_surprise: "¡Sorpréndeme!", gm_no_game: "Ningún juego activo", gm_playing: "Jugando:",
    launch_failed: "Error al iniciar", game_closed: "cerrado.", played_suffix: "jugados", stores_word: "tiendas",
    set_general: "General", set_appearance: "Apariencia", set_library: "Biblioteca", set_controller: "Mando", set_about: "Acerca de",
    set_language: "Idioma", set_language_hint: "Idioma de la interfaz.",
    hub_sub: "Emuladores, Recomp Launcher, Almacenamiento, Guardados y Moonlight / WoL.",
    hub_emulators: "Emuladores y Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Almacenamiento",
    hub_savesync: "Sinc. Guardados", hub_streaming: "Streaming y WoL",
  },
  de: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Downloads", nav_hub: "Konsolen-Hub", nav_add: "Hinzufügen", nav_updates: "Updates",
    nav_advanced: "Erweitert", nav_settings: "Einstellungen", nav_screen: "Vollbild", nav_minimize: "Minimieren", nav_quit: "Beenden",
    btn_add_game: "Spiel hinzufügen", btn_close: "Schließen", btn_save: "Speichern", btn_rescan: "Stores aktualisieren",
    tab_home: "Start", tab_all: "Alle", tab_installed: "Installiert", tab_favorites: "Favoriten", tab_unplayed: "Ungespielt",
    all_stores: "Alle Stores", search_ph: "Spiele suchen…",
    row_continue: "Weiterspielen", row_favorites: "Favoriten", row_ready: "Bereit zum Installieren", row_library: "Deine Bibliothek", row_stores: "Stores",
    state_installed: "Installiert", state_not_installed: "Nicht installiert", state_cloud: "Cloud",
    state_ready_play: "Spielbereit", state_ready_install: "Installierbar",
    btn_play: "▶ Spielen", btn_install: "⬇ Installieren", btn_cancel_dl: "✕ Abbrechen", btn_downloading: "Lädt",
    btn_fav: "☆ Favorit", btn_favorited: "★ Favorit", btn_game_settings: "Spieloptionen", btn_open: "Öffnen",
    stores_title: "Stores & Konten", stores_intro: "Einmal anmelden — Spiele direkt in OmniPlay herunterladen und starten.",
    downloads_title: "Downloads", downloads_sub: "Spiele werden direkt in OmniPlay heruntergeladen und installiert.",
    manual_title: "Spiel manuell hinzufügen", manual_sub: "Wähle eine ausführbare Datei oder ziehe sie direkt hierher.",
    empty_title: "Deine Bibliothek ist bereit", empty_sub: "Verbinde Steam, Epic, GOG, Amazon oder itch.io — oder füge ein lokales Spiel hinzu.",
    empty_cta: "Store verbinden oder Spiel hinzufügen",
    foot_play: "Spielen", foot_back: "Zurück", foot_fav: "Favorit", foot_opts: "Optionen", foot_nav: "Steuerung mit D-Pad, Stick oder Pfeiltasten",
    gm_title: "⚡ Gaming-Modus", gm_sub: "Mehr Leistung und Hintergrund-Apps beim Spielen pausieren.", gm_status_label: "Status",
    gm_enable: "Aktivieren", gm_disable: "Deaktivieren", gm_ram: "RAM", gm_battery: "Akku", gm_disk: "Speicher",
    gm_detected_apps: "Aktive Hintergrund-Apps", gm_detected_hint: "Wähle Apps, die im Gaming-Modus pausiert werden sollen.",
    gm_no_apps: "Keine schweren Hintergrund-Apps erkannt.", gm_rules: "Leistungsregeln",
    gm_auto: "Automatisch beim Spielstart aktivieren", gm_power: "Höchstleistung-Energieplan", gm_sleep: "Standby & Bildschirmsperre verhindern",
    gm_surprise: "Überrasch mich!", gm_no_game: "Kein Spiel aktiv", gm_playing: "Spielt:",
    launch_failed: "Start fehlgeschlagen:", game_closed: "beendet.", played_suffix: "gespielt", stores_word: "Stores",
    set_general: "Allgemein", set_appearance: "Design", set_library: "Bibliothek", set_controller: "Controller", set_about: "Über",
    set_language: "Sprache", set_language_hint: "Sprache der Benutzeroberfläche.",
    hub_sub: "Emulatoren, Recomp Launcher, Speicher, Save-Sync & Moonlight / WoL.",
    hub_emulators: "Emulatoren & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Speicher & Bereinigung",
    hub_savesync: "Save-Sync", hub_streaming: "Streaming & WoL",
  },
  it: {
    nav_home: "Home", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Store",
    nav_downloads: "Download", nav_hub: "Console Hub", nav_add: "Aggiungi", nav_updates: "Aggiorn.",
    nav_advanced: "Avanzate", nav_settings: "Impostazioni", nav_screen: "Schermo", nav_minimize: "Riduci", nav_quit: "Esci",
    btn_add_game: "Aggiungi gioco", btn_close: "Chiudi", btn_save: "Salva", btn_rescan: "Aggiorna store",
    tab_home: "Home", tab_all: "Tutti", tab_installed: "Installati", tab_favorites: "Preferiti", tab_unplayed: "Non giocati",
    all_stores: "Tutti gli store", search_ph: "Cerca giochi…",
    row_continue: "Continua a giocare", row_favorites: "Preferiti", row_ready: "Pronti da installare", row_library: "La tua libreria", row_stores: "Store",
    state_installed: "Installato", state_not_installed: "Non installato", state_cloud: "Cloud",
    state_ready_play: "Pronto per giocare", state_ready_install: "Pronto da installare",
    btn_play: "▶ Gioca", btn_install: "⬇ Installa", btn_cancel_dl: "✕ Annulla", btn_downloading: "Download",
    btn_fav: "☆ Preferito", btn_favorited: "★ Preferito", btn_game_settings: "Opzioni gioco", btn_open: "Apri",
    stores_title: "Store e account", stores_intro: "Accedi una volta nell'app: scarica e avvia i giochi direttamente da OmniPlay.",
    downloads_title: "Download", downloads_sub: "I giochi si scaricano e si installano dentro OmniPlay.",
    manual_title: "Aggiungi gioco manualmente", manual_sub: "Seleziona un eseguibile o trascina un gioco su OmniPlay.",
    empty_title: "La tua libreria è pronta", empty_sub: "Collega Steam, Epic, GOG, Amazon o itch.io, oppure aggiungi un gioco locale.",
    empty_cta: "Collega uno store o aggiungi un gioco",
    foot_play: "Gioca", foot_back: "Indietro", foot_fav: "Preferito", foot_opts: "Opzioni", foot_nav: "Naviga con D-pad, stick o frecce",
    gm_title: "⚡ Modalità Gaming", gm_sub: "Massimizza le prestazioni e sospendi le app in background.", gm_status_label: "Stato",
    gm_enable: "Attiva", gm_disable: "Disattiva", gm_ram: "RAM", gm_battery: "Batteria", gm_disk: "Disco",
    gm_detected_apps: "App attive in background", gm_detected_hint: "Seleziona le app da mettere in pausa in Modalità Gaming.",
    gm_no_apps: "Nessuna app pesante rilevata.", gm_rules: "Regole prestazioni",
    gm_auto: "Attiva automaticamente all'avvio di un gioco", gm_power: "Profilo Alte Prestazioni", gm_sleep: "Impedisci sospensione",
    gm_surprise: "Sorprendimi!", gm_no_game: "Nessun gioco in corso", gm_playing: "In gioco:",
    launch_failed: "Avvio fallito per", game_closed: "chiuso.", played_suffix: "giocate", stores_word: "store",
    set_general: "Generale", set_appearance: "Aspetto", set_library: "Libreria", set_controller: "Controller", set_about: "Info",
    set_language: "Lingua", set_language_hint: "Lingua dell'interfaccia.",
    hub_sub: "Emulatori, Recomp Launcher, Spazio, Salvataggi e Moonlight / WoL.",
    hub_emulators: "Emulatori & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Spazio & Pulizia",
    hub_savesync: "Salvataggi", hub_streaming: "Streaming & WoL",
  },
  pt: {
    nav_home: "Início", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Lojas",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Adicionar", nav_updates: "Atualiz.",
    nav_advanced: "Avançado", nav_settings: "Definições", nav_screen: "Tela", nav_minimize: "Minimizar", nav_quit: "Sair",
    btn_add_game: "Adicionar jogo", btn_close: "Fechar", btn_save: "Salvar", btn_rescan: "Atualizar lojas",
    tab_home: "Início", tab_all: "Todos", tab_installed: "Instalados", tab_favorites: "Favoritos", tab_unplayed: "Não jogados",
    all_stores: "Todas as lojas", search_ph: "Procurar jogos…",
    row_continue: "Continuar jogando", row_favorites: "Favoritos", row_ready: "Prontos para instalar", row_library: "Sua biblioteca", row_stores: "Lojas",
    state_installed: "Instalado", state_not_installed: "Não instalado", state_cloud: "Nuvem",
    state_ready_play: "Pronto para jogar", state_ready_install: "Pronto para instalar",
    btn_play: "▶ Jogar", btn_install: "⬇ Instalar", btn_cancel_dl: "✕ Cancelar", btn_downloading: "Baixando",
    btn_fav: "☆ Favorito", btn_favorited: "★ Favorito", btn_game_settings: "Opções do jogo", btn_open: "Abrir",
    stores_title: "Lojas e contas", stores_intro: "Conecte uma vez no app — baixe e jogue diretamente no OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Os jogos são baixados e instalados diretamente no OmniPlay.",
    manual_title: "Adicionar jogo manualmente", manual_sub: "Escolha um executável ou arraste um jogo para o OmniPlay.",
    empty_title: "Sua biblioteca está pronta", empty_sub: "Conecte Steam, Epic, GOG, Amazon ou itch.io — ou adicione um jogo local.",
    empty_cta: "Conectar loja ou adicionar jogo",
    foot_play: "Jogar", foot_back: "Voltar", foot_fav: "Favorito", foot_opts: "Opções", foot_nav: "Navegue com D-pad, analógico ou setas",
    gm_title: "⚡ Modo Gaming", gm_sub: "Otimiza o desempenho e pausa apps pesados em segundo plano.", gm_status_label: "Estado",
    gm_enable: "Ativar", gm_disable: "Desativar", gm_ram: "RAM", gm_battery: "Bateria", gm_disk: "Disco",
    gm_detected_apps: "Apps em segundo plano", gm_detected_hint: "Marque os apps para pausar no Modo Gaming.",
    gm_no_apps: "Nenhum app pesado detectado.", gm_rules: "Regras de desempenho",
    gm_auto: "Ativar automaticamente ao abrir um jogo", gm_power: "Plano de Alto Desempenho", gm_sleep: "Impedir suspensão",
    gm_surprise: "Surpreenda-me!", gm_no_game: "Nenhum jogo em execução", gm_playing: "Jogando:",
    launch_failed: "Falha ao iniciar", game_closed: "fechado.", played_suffix: "jogadas", stores_word: "lojas",
    set_general: "Geral", set_appearance: "Aparência", set_library: "Biblioteca", set_controller: "Controle", set_about: "Sobre",
    set_language: "Idioma", set_language_hint: "Idioma da interface.",
    hub_sub: "Emuladores, Recomp Launcher, Armazenamento, Saves e Moonlight / WoL.",
    hub_emulators: "Emuladores & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Armazenamento",
    hub_savesync: "Sinc. Saves", hub_streaming: "Streaming & WoL",
  },
  nl: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Winkels",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Toevoegen", nav_updates: "Updates",
    nav_advanced: "Geavanceerd", nav_settings: "Instellingen", nav_screen: "Scherm", nav_minimize: "Minimaliseren", nav_quit: "Sluiten",
    btn_add_game: "Game toevoegen", btn_close: "Sluiten", btn_save: "Opslaan", btn_rescan: "Winkels vernieuwen",
    tab_home: "Start", tab_all: "Alle", tab_installed: "Geïnstalleerd", tab_favorites: "Favorieten", tab_unplayed: "Ongespeeld",
    all_stores: "Alle winkels", search_ph: "Games zoeken…",
    row_continue: "Verder spelen", row_favorites: "Favorieten", row_ready: "Klaar om te installeren", row_library: "Jouw bibliotheek", row_stores: "Winkels",
    state_installed: "Geïnstalleerd", state_not_installed: "Niet geïnstalleerd", state_cloud: "Cloud",
    state_ready_play: "Klaar om te spelen", state_ready_install: "Klaar om te installeren",
    btn_play: "▶ Spelen", btn_install: "⬇ Installeren", btn_cancel_dl: "✕ Annuleren", btn_downloading: "Downloaden",
    btn_fav: "☆ Favoriet", btn_favorited: "★ Favoriet", btn_game_settings: "Game-opties", btn_open: "Openen",
    stores_title: "Winkels & accounts", stores_intro: "Eenmaal inloggen — games direct downloaden en starten in OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Games worden direct in OmniPlay gedownload en geïnstalleerd.",
    manual_title: "Game handmatig toevoegen", manual_sub: "Kies een uitvoerbaar bestand of sleep een game naar OmniPlay.",
    empty_title: "Je bibliotheek is klaar", empty_sub: "Verbind Steam, Epic, GOG, Amazon of itch.io — of voeg een lokale game toe.",
    empty_cta: "Winkel verbinden of game toevoegen",
    foot_play: "Spelen", foot_back: "Terug", foot_fav: "Favoriet", foot_opts: "Opties", foot_nav: "Navigeer met D-pad, stick of pijltjes",
    gm_title: "⚡ Gaming-modus", gm_sub: "Verhoog prestaties en pauzeer zware achtergrond-apps.", gm_status_label: "Status",
    gm_enable: "Inschakelen", gm_disable: "Uitschakelen", gm_ram: "RAM", gm_battery: "Batterij", gm_disk: "Schijf",
    gm_detected_apps: "Actieve achtergrond-apps", gm_detected_hint: "Vink apps aan om te pauzeren tijdens Gaming-modus.",
    gm_no_apps: "Geen zware apps gedetecteerd.", gm_rules: "Prestatieregels",
    gm_auto: "Automatisch inschakelen bij starten", gm_power: "Hoge prestaties energieplan", gm_sleep: "Slaapstand voorkomen",
    gm_surprise: "Verras me!", gm_no_game: "Geen game actief", gm_playing: "Speelt:",
    launch_failed: "Starten mislukt:", game_closed: "gesloten.", played_suffix: "gespeeld", stores_word: "winkels",
    set_general: "Algemeen", set_appearance: "Uiterlijk", set_library: "Bibliotheek", set_controller: "Controller", set_about: "Over",
    set_language: "Taal", set_language_hint: "Taal van de interface.",
    hub_sub: "Emulators, Recomp Launcher, Opslag, Save Sync en Moonlight / WoL.",
    hub_emulators: "Emulators & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Opslag & Opschonen",
    hub_savesync: "Save Sync", hub_streaming: "Streaming & WoL",
  },
  pl: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Sklepy",
    nav_downloads: "Pobieranie", nav_hub: "Centrum Konsoli", nav_add: "Dodaj", nav_updates: "Aktualiz.",
    nav_advanced: "Zaawans.", nav_settings: "Ustawienia", nav_screen: "Ekran", nav_minimize: "Minimalizuj", nav_quit: "Wyjdź",
    btn_add_game: "Dodaj grę", btn_close: "Zamknij", btn_save: "Zapisz", btn_rescan: "Odśwież sklepy",
    tab_home: "Start", tab_all: "Wszystkie", tab_installed: "Zainstalowane", tab_favorites: "Ulubione", tab_unplayed: "Nierozegrane",
    all_stores: "Wszystkie sklepy", search_ph: "Szukaj gier…",
    row_continue: "Kontynuuj grę", row_favorites: "Ulubione", row_ready: "Gotowe do instalacji", row_library: "Twoja biblioteka", row_stores: "Sklepy",
    state_installed: "Zainstalowano", state_not_installed: "Nie zainstalowano", state_cloud: "Chmura",
    state_ready_play: "Gotowe do gry", state_ready_install: "Gotowe do instalacji",
    btn_play: "▶ Graj", btn_install: "⬇ Zainstaluj", btn_cancel_dl: "✕ Anuluj", btn_downloading: "Pobieranie",
    btn_fav: "☆ Ulubione", btn_favorited: "★ Ulubione", btn_game_settings: "Opcje gry", btn_open: "Otwórz",
    stores_title: "Sklepy i konta", stores_intro: "Połącz raz w aplikacji — pobieraj i uruchamiaj gry prosto z OmniPlay.",
    downloads_title: "Pobieranie", downloads_sub: "Gry pobierają się i instalują bezpośrednio w OmniPlay.",
    manual_title: "Dodaj grę ręcznie", manual_sub: "Wskaż plik wykonywalny lub przeciągnij grę na okno OmniPlay.",
    empty_title: "Twoja biblioteka jest gotowa", empty_sub: "Połącz Steam, Epic, GOG, Amazon lub itch.io albo dodaj grę z dysku.",
    empty_cta: "Połącz sklep lub dodaj grę",
    foot_play: "Graj", foot_back: "Wstecz", foot_fav: "Ulubione", foot_opts: "Opcje", foot_nav: "Nawiguj padem lub strzałkami",
    gm_title: "⚡ Tryb Gaming", gm_sub: "Zwiększ wydajność i wstrzymaj ciężkie aplikacje w tle.", gm_status_label: "Status",
    gm_enable: "Włącz", gm_disable: "Wyłącz", gm_ram: "RAM", gm_battery: "Bateria", gm_disk: "Dysk",
    gm_detected_apps: "Aplikacje w tle", gm_detected_hint: "Zaznacz aplikacje do wstrzymania w Trybie Gaming.",
    gm_no_apps: "Brak wykrytych ciężkich aplikacji.", gm_rules: "Reguły wydajności",
    gm_auto: "Włącz automatycznie przy uruchomieniu gry", gm_power: "Plan Wysokiej Wydajności", gm_sleep: "Blokuj uśpienie ekranu",
    gm_surprise: "Zaskocz mnie!", gm_no_game: "Brak aktywnej gry", gm_playing: "Grasz w:",
    launch_failed: "Nie udało się uruchomić", game_closed: "zamknięto.", played_suffix: "gry", stores_word: "sklepy",
    set_general: "Ogólne", set_appearance: "Wygląd", set_library: "Biblioteka", set_controller: "Kontroler", set_about: "O aplikacji",
    set_language: "Język", set_language_hint: "Język interfejsu.",
    hub_sub: "Emulatory, Recomp Launcher, Miejsce na dysku, Zapisy i Moonlight / WoL.",
    hub_emulators: "Emulatory i Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Dysk i Czyszczenie",
    hub_savesync: "Synchronizacja", hub_streaming: "Streaming i WoL",
  },
  ru: {
    nav_home: "Главная", nav_bigpicture: "Big Picture", nav_gaming: "Игровой", nav_stores: "Магазины",
    nav_downloads: "Загрузки", nav_hub: "Консоль Хаб", nav_add: "Добавить", nav_updates: "Обновл.",
    nav_advanced: "Расшир.", nav_settings: "Настройки", nav_screen: "Экран", nav_minimize: "Свернуть", nav_quit: "Выход",
    btn_add_game: "Добавить игру", btn_close: "Закрыть", btn_save: "Сохранить", btn_rescan: "Обновить магазины",
    tab_home: "Главная", tab_all: "Все", tab_installed: "Установленные", tab_favorites: "Избранное", tab_unplayed: "Неигранные",
    all_stores: "Все магазины", search_ph: "Поиск игр…",
    row_continue: "Продолжить игру", row_favorites: "Избранное", row_ready: "Готовы к установке", row_library: "Библиотека", row_stores: "Магазины",
    state_installed: "Установлено", state_not_installed: "Не установлено", state_cloud: "Облако",
    state_ready_play: "Готово к запуску", state_ready_install: "Готово к установке",
    btn_play: "▶ Играть", btn_install: "⬇ Установить", btn_cancel_dl: "✕ Отмена", btn_downloading: "Загрузка",
    btn_fav: "☆ В избранное", btn_favorited: "★ Избранное", btn_game_settings: "Настройки игры", btn_open: "Открыть",
    stores_title: "Магазины и аккаунты", stores_intro: "Войдите один раз — загружайте и запускайте игры прямо в OmniPlay.",
    downloads_title: "Загрузки", downloads_sub: "Игры загружаются и устанавливаются прямо внутри OmniPlay.",
    manual_title: "Добавить игру вручную", manual_sub: "Выберите исполняемый файл или перетащите игру в OmniPlay.",
    empty_title: "Библиотека готова", empty_sub: "Подключите Steam, Epic, GOG, Amazon или itch.io — или добавьте игру с диска.",
    empty_cta: "Подключить магазин или добавить игру",
    foot_play: "Играть", foot_back: "Назад", foot_fav: "Избранное", foot_opts: "Опции", foot_nav: "Навигация геймпадом или стрелками",
    gm_title: "⚡ Игровой режим", gm_sub: "Максимум производительности и пауза фоновых программ.", gm_status_label: "Статус",
    gm_enable: "Включить", gm_disable: "Выключить", gm_ram: "ОЗУ", gm_battery: "Батарея", gm_disk: "Диск",
    gm_detected_apps: "Фоновые приложения", gm_detected_hint: "Отметьте приложения для паузы в Игровом режиме.",
    gm_no_apps: "Тяжёлых фоновых приложений не найдено.", gm_rules: "Правила производительности",
    gm_auto: "Включать автоматически при запуске игры", gm_power: "План высокой производительности", gm_sleep: "Запретить сон экрана",
    gm_surprise: "Удиви меня!", gm_no_game: "Нет запущенных игр", gm_playing: "Играет:",
    launch_failed: "Ошибка запуска", game_closed: "закрыто.", played_suffix: "в игре", stores_word: "магазина",
    set_general: "Общие", set_appearance: "Внешний вид", set_library: "Библиотека", set_controller: "Геймпад", set_about: "О программе",
    set_language: "Язык", set_language_hint: "Язык интерфейса.",
    hub_sub: "Эмуляторы, Recomp Launcher, Диск, Сохранения и Moonlight / WoL.",
    hub_emulators: "Эмуляторы и Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Диск и очистка",
    hub_savesync: "Сохранения", hub_streaming: "Стриминг и WoL",
  },
  ja: {
    nav_home: "ホーム", nav_bigpicture: "Big Picture", nav_gaming: "ゲーミング", nav_stores: "ストア",
    nav_downloads: "ダウンロード", nav_hub: "コンソールハブ", nav_add: "追加", nav_updates: "更新",
    nav_advanced: "詳細", nav_settings: "設定", nav_screen: "画面", nav_minimize: "最小化", nav_quit: "終了",
    btn_add_game: "ゲームを追加", btn_close: "閉じる", btn_save: "保存", btn_rescan: "ストアを再スキャン",
    tab_home: "ホーム", tab_all: "すべて", tab_installed: "インストール済", tab_favorites: "お気に入り", tab_unplayed: "未プレイ",
    all_stores: "すべてのストア", search_ph: "ゲームを検索…",
    row_continue: "続きをプレイ", row_favorites: "お気に入り", row_ready: "インストール可能", row_library: "ライブラリ", row_stores: "ストア",
    state_installed: "インストール済", state_not_installed: "未インストール", state_cloud: "クラウド",
    state_ready_play: "プレイ可能", state_ready_install: "インストール可能",
    btn_play: "▶ プレイ", btn_install: "⬇ インストール", btn_cancel_dl: "✕ キャンセル", btn_downloading: "ダウンロード中",
    btn_fav: "☆ お気に入り", btn_favorited: "★ お気に入り", btn_game_settings: "ゲーム設定", btn_open: "開く",
    stores_title: "ストアとアカウント", stores_intro: "アプリ内で一度連携すれば、OmniPlayから直接ダウンロード・起動できます。",
    downloads_title: "ダウンロード", downloads_sub: "ゲームはOmniPlay内で直接ダウンロード・インストールされます。",
    manual_title: "手動でゲームを追加", manual_sub: "実行ファイルを選択するか、ウィンドウへドラッグ＆ドロップしてください。",
    empty_title: "ライブラリの準備完了", empty_sub: "Steam、Epic、GOG、Amazon、itch.ioを連携するか、ローカルゲームを追加してください。",
    empty_cta: "ストアを連携・ゲームを追加",
    foot_play: "プレイ", foot_back: "戻る", foot_fav: "お気に入り", foot_opts: "ゲーム設定", foot_nav: "方向キーまたはスティックで操作",
    gm_title: "⚡ ゲーミングモード", gm_sub: "パフォーマンスを最適化し、重いバックグラウンドアプリを一時停止します。", gm_status_label: "状態",
    gm_enable: "有効化", gm_disable: "無効化", gm_ram: "RAM", gm_battery: "バッテリー", gm_disk: "空き容量",
    gm_detected_apps: "実行中のバックグラウンドアプリ", gm_detected_hint: "ゲーミングモード時に一時停止するアプリを選択してください。",
    gm_no_apps: "重いアプリは検出されませんでした。", gm_rules: "パフォーマンス設定",
    gm_auto: "ゲーム起動時に自動で有効化", gm_power: "高パフォーマンス電源プラン", gm_sleep: "スリープと画面ロックを防止",
    gm_surprise: "おまかせ起動！", gm_no_game: "実行中のゲームなし", gm_playing: "プレイ中:",
    launch_failed: "起動に失敗しました:", game_closed: "を終了しました。", played_suffix: "プレイ", stores_word: "ストア",
    set_general: "一般", set_appearance: "外観", set_library: "ライブラリ", set_controller: "コントローラー", set_about: "情報",
    set_language: "言語", set_language_hint: "UIの表示言語。",
    hub_sub: "エミュレーター、Recomp Launcher、ストレージ、セーブ同期、Moonlight / WoL。",
    hub_emulators: "エミュレーター & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "ストレージ整理",
    hub_savesync: "セーブ同期", hub_streaming: "ストリーミング & WoL",
  },
  ko: {
    nav_home: "홈", nav_bigpicture: "Big Picture", nav_gaming: "게이밍", nav_stores: "스토어",
    nav_downloads: "다운로드", nav_hub: "콘솔 허브", nav_add: "추가", nav_updates: "업데이트",
    nav_advanced: "고급", nav_settings: "설정", nav_screen: "화면", nav_minimize: "최소화", nav_quit: "종료",
    btn_add_game: "게임 추가", btn_close: "닫기", btn_save: "저장", btn_rescan: "스토어 새로고침",
    tab_home: "홈", tab_all: "전체", tab_installed: "설치됨", tab_favorites: "즐겨찾기", tab_unplayed: "미플레이",
    all_stores: "모든 스토어", search_ph: "게임 검색…",
    row_continue: "이어서 플레이", row_favorites: "즐겨찾기", row_ready: "설치 가능", row_library: "내 라이브러리", row_stores: "스토어",
    state_installed: "설치됨", state_not_installed: "미설치", state_cloud: "클라우드",
    state_ready_play: "플레이 준비됨", state_ready_install: "설치 준비됨",
    btn_play: "▶ 플레이", btn_install: "⬇ 설치", btn_cancel_dl: "✕ 취소", btn_downloading: "다운로드 중",
    btn_fav: "☆ 즐겨찾기", btn_favorited: "★ 즐겨찾기", btn_game_settings: "게임 설정", btn_open: "열기",
    stores_title: "스토어 및 계정", stores_intro: "앱 내에서 한 번만 연결하면 OmniPlay에서 바로 다운로드하고 실행할 수 있습니다.",
    downloads_title: "다운로드", downloads_sub: "게임이 OmniPlay 내에서 직접 다운로드 및 설치됩니다.",
    manual_title: "수동으로 게임 추가", manual_sub: "실행 파일을 선택하거나 창에 드래그 앤 드롭하세요.",
    empty_title: "라이브러리 준비 완료", empty_sub: "Steam, Epic, GOG, Amazon, itch.io를 연결하거나 로컬 게임을 추가하세요.",
    empty_cta: "스토어 연결 또는 게임 추가",
    foot_play: "플레이", foot_back: "뒤로", foot_fav: "즐겨찾기", foot_opts: "게임 설정", foot_nav: "방향키 또는 스틱으로 이동",
    gm_title: "⚡ 게이밍 모드", gm_sub: "성능을 높이고 백그라운드 앱을 일시 정지합니다.", gm_status_label: "상태",
    gm_enable: "켜기", gm_disable: "끄기", gm_ram: "RAM", gm_battery: "배터리", gm_disk: "디스크",
    gm_detected_apps: "실행 중인 백그라운드 앱", gm_detected_hint: "게이밍 모드에서 일시 정지할 앱을 선택하세요.",
    gm_no_apps: "감지된 무거운 앱이 없습니다.", gm_rules: "성능 규칙",
    gm_auto: "게임 실행 시 자동 활성화", gm_power: "고성능 전원 모드", gm_sleep: "절전 및 화면 잠금 방지",
    gm_surprise: "랜덤 추천!", gm_no_game: "실행 중인 게임 없음", gm_playing: "플레이 중:",
    launch_failed: "실행 실패:", game_closed: "종료됨.", played_suffix: "플레이", stores_word: "스토어",
    set_general: "일반", set_appearance: "외관", set_library: "라이브러리", set_controller: "컨트롤러", set_about: "정보",
    set_language: "언어", set_language_hint: "인터페이스 언어.",
    hub_sub: "에뮬레이터, Recomp Launcher, 저장소, 세이브 동기화, Moonlight / WoL.",
    hub_emulators: "에뮬레이터 & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "저장소 정리",
    hub_savesync: "세이브 동기화", hub_streaming: "스트리밍 & WoL",
  },
  zh: {
    nav_home: "主页", nav_bigpicture: "大屏模式", nav_gaming: "游戏模式", nav_stores: "商店",
    nav_downloads: "下载", nav_hub: "主机中心", nav_add: "添加", nav_updates: "更新",
    nav_advanced: "高级", nav_settings: "设置", nav_screen: "全屏", nav_minimize: "最小化", nav_quit: "退出",
    btn_add_game: "添加游戏", btn_close: "关闭", btn_save: "保存", btn_rescan: "刷新商店",
    tab_home: "主页", tab_all: "全部", tab_installed: "已安装", tab_favorites: "收藏", tab_unplayed: "未游玩",
    all_stores: "所有商店", search_ph: "搜索游戏…",
    row_continue: "继续游玩", row_favorites: "收藏夹", row_ready: "可安装", row_library: "我的游戏库", row_stores: "商店",
    state_installed: "已安装", state_not_installed: "未安装", state_cloud: "云端",
    state_ready_play: "可游玩", state_ready_install: "可安装",
    btn_play: "▶ 开始游戏", btn_install: "⬇ 安装", btn_cancel_dl: "✕ 取消下载", btn_downloading: "下载中",
    btn_fav: "☆ 收藏", btn_favorited: "★ 已收藏", btn_game_settings: "游戏选项", btn_open: "打开",
    stores_title: "商店与账号", stores_intro: "在应用内登录一次，即可直接在 OmniPlay 下载并启动游戏。",
    downloads_title: "下载管理", downloads_sub: "游戏将直接在 OmniPlay 内下载并安装。",
    manual_title: "手动添加游戏", manual_sub: "选择可执行文件，或将游戏直接拖放到窗口中。",
    empty_title: "游戏库已就绪", empty_sub: "连接 Steam、Epic、GOG、Amazon 或 itch.io，或添加本地游戏。",
    empty_cta: "连接商店或添加游戏",
    foot_play: "开始", foot_back: "返回", foot_fav: "收藏", foot_opts: "游戏选项", foot_nav: "使用手柄方向键、摇杆或键盘方向键导航",
    gm_title: "⚡ 游戏模式", gm_sub: "提升性能并在游玩时暂停高占用后台应用。", gm_status_label: "状态",
    gm_enable: "开启", gm_disable: "关闭", gm_ram: "内存", gm_battery: "电量", gm_disk: "磁盘",
    gm_detected_apps: "运行中的后台应用", gm_detected_hint: "勾选在游戏模式激活时自动暂停的应用。",
    gm_no_apps: "当前未检测到高占用后台应用。", gm_rules: "性能规则",
    gm_auto: "启动游戏时自动开启", gm_power: "高性能电源计划", gm_sleep: "阻止系统休眠和锁屏",
    gm_surprise: "随机选一款！", gm_no_game: "暂无运行中的游戏", gm_playing: "正在游玩：",
    launch_failed: "启动失败：", game_closed: "已关闭。", played_suffix: "已玩", stores_word: "个商店",
    set_general: "常规", set_appearance: "外观", set_library: "游戏库", set_controller: "手柄", set_about: "关于",
    set_language: "语言", set_language_hint: "界面显示语言。",
    hub_sub: "模拟器、Recomp 启动器、存储清理、存档同步与 Moonlight / 远程唤醒。",
    hub_emulators: "模拟器与 Switch 1", hub_recomp: "Recomp 启动器", hub_storage: "存储与清理",
    hub_savesync: "存档同步", hub_streaming: "串流与 WoL",
  },
  tr: {
    nav_home: "Ana Sayfa", nav_bigpicture: "Big Picture", nav_gaming: "Oyun Modu", nav_stores: "Mağazalar",
    nav_downloads: "İndirmeler", nav_hub: "Konsol Merkezi", nav_add: "Ekle", nav_updates: "Güncelleme",
    nav_advanced: "Gelişmiş", nav_settings: "Ayarlar", nav_screen: "Ekran", nav_minimize: "Küçült", nav_quit: "Çıkış",
    btn_add_game: "Oyun ekle", btn_close: "Kapat", btn_save: "Kaydet", btn_rescan: "Mağazaları yenile",
    tab_home: "Ana Sayfa", tab_all: "Tümü", tab_installed: "Yüklü", tab_favorites: "Favoriler", tab_unplayed: "Oynanmamış",
    all_stores: "Tüm mağazalar", search_ph: "Oyun ara…",
    row_continue: "Oynamaya devam et", row_favorites: "Favoriler", row_ready: "Yüklemeye hazır", row_library: "Kütüphanen", row_stores: "Mağazalar",
    state_installed: "Yüklü", state_not_installed: "Yüklü değil", state_cloud: "Bulut",
    state_ready_play: "Oynamaya hazır", state_ready_install: "Yüklemeye hazır",
    btn_play: "▶ Oyna", btn_install: "⬇ Yükle", btn_cancel_dl: "✕ İptal", btn_downloading: "İndiriliyor",
    btn_fav: "☆ Favori", btn_favorited: "★ Favori", btn_game_settings: "Oyun ayarları", btn_open: "Aç",
    stores_title: "Mağazalar ve hesaplar", stores_intro: "Bir kez bağlan — oyunları doğrudan OmniPlay içinden indir ve başlat.",
    downloads_title: "İndirmeler", downloads_sub: "Oyunlar doğrudan OmniPlay içinde indirilir ve kurulur.",
    manual_title: "Manuel oyun ekle", manual_sub: "Bir çalıştırılabilir dosya seçin veya oyunu OmniPlay'e sürükleyin.",
    empty_title: "Kütüphanen hazır", empty_sub: "Steam, Epic, GOG, Amazon veya itch.io bağla ya da yerel bir oyun ekle.",
    empty_cta: "Mağaza bağla veya oyun ekle",
    foot_play: "Oyna", foot_back: "Geri", foot_fav: "Favori", foot_opts: "Ayarlar", foot_nav: "D-pad, analog veya ok tuşlarıyla gezin",
    gm_title: "⚡ Oyun Modu", gm_sub: "Performansı artır ve ağır arka plan uygulamalarını duraklat.", gm_status_label: "Durum",
    gm_enable: "Aç", gm_disable: "Kapat", gm_ram: "RAM", gm_battery: "Pil", gm_disk: "Disk",
    gm_detected_apps: "Arka plan uygulamaları", gm_detected_hint: "Oyun Modu açıkken duraklatılacak uygulamaları seçin.",
    gm_no_apps: "Ağır arka plan uygulaması bulunamadı.", gm_rules: "Performans kuralları",
    gm_auto: "Oyun başlarken otomatik aç", gm_power: "Yüksek Performans güç planı", gm_sleep: "Uyku modunu engelle",
    gm_surprise: "Beni Şaşırt!", gm_no_game: "Çalışan oyun yok", gm_playing: "Oynanıyor:",
    launch_failed: "Başlatılamadı:", game_closed: "kapandı.", played_suffix: "oynandı", stores_word: "mağaza",
    set_general: "Genel", set_appearance: "Görünüm", set_library: "Kütüphane", set_controller: "Kontrolcü", set_about: "Hakkında",
    set_language: "Dil", set_language_hint: "Arayüz dili.",
    hub_sub: "Emülatörler, Recomp Launcher, Depolama, Kayıt Eşitleme ve Moonlight / WoL.",
    hub_emulators: "Emülatörler & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Depolama & Temizlik",
    hub_savesync: "Kayıt Eşitleme", hub_streaming: "Akış & WoL",
  },
  ar: {
    nav_home: "الرئيسية", nav_bigpicture: "الشاشة الكبيرة", nav_gaming: "وضع اللعب", nav_stores: "المتاجر",
    nav_downloads: "التنزيلات", nav_hub: "مركز الألعاب", nav_add: "إضافة", nav_updates: "التحديثات",
    nav_advanced: "متقدم", nav_settings: "الإعدادات", nav_screen: "الشاشة", nav_minimize: "تصغير", nav_quit: "خروج",
    btn_add_game: "إضافة لعبة", btn_close: "إغلاق", btn_save: "حفظ", btn_rescan: "تحديث المتاجر",
    tab_home: "الرئيسية", tab_all: "الكل", tab_installed: "المثبتة", tab_favorites: "المفضلة", tab_unplayed: "لم تُلعب",
    all_stores: "كل المتاجر", search_ph: "ابحث عن لعبة…",
    row_continue: "متابعة اللعب", row_favorites: "المفضلة", row_ready: "جاهزة للتثبيت", row_library: "مكتبتك", row_stores: "المتاجر",
    state_installed: "مثبتة", state_not_installed: "غير مثبتة", state_cloud: "سحابي",
    state_ready_play: "جاهزة للعب", state_ready_install: "جاهزة للتثبيت",
    btn_play: "▶ العب", btn_install: "⬇ تثبيت", btn_cancel_dl: "✕ إلغاء", btn_downloading: "جاري التنزيل",
    btn_fav: "☆ مفضلة", btn_favorited: "★ مفضلة", btn_game_settings: "إعدادات اللعبة", btn_open: "فتح",
    stores_title: "المتاجر والحسابات", stores_intro: "سجّل الدخول مرة واحدة داخل التطبيق لتنزيل الألعاب وتشغيلها مباشرة.",
    downloads_title: "التنزيلات", downloads_sub: "يتم تنزيل الألعاب وتثبيتها مباشرة داخل OmniPlay.",
    manual_title: "إضافة لعبة يدوياً", manual_sub: "اختر ملف التشغيل أو اسحب اللعبة وأفلتها هنا.",
    empty_title: "مكتبتك جاهزة", empty_sub: "اربط Steam أو Epic أو GOG أو Amazon أو itch.io أو أضف لعبة محلية.",
    empty_cta: "ربط متجر أو إضافة لعبة",
    foot_play: "العب", foot_back: "رجوع", foot_fav: "مفضلة", foot_opts: "إعدادات", foot_nav: "تنقّل بذراع التحكم أو الأسهم",
    gm_title: "⚡ وضع اللعب", gm_sub: "تحسين الأداء وإيقاف التطبيقات الثقيلة في الخلفية مؤقتاً.", gm_status_label: "الحالة",
    gm_enable: "تفعيل", gm_disable: "إيقاف", gm_ram: "الذاكرة", gm_battery: "البطارية", gm_disk: "القرص",
    gm_detected_apps: "تطبيقات الخلفية النشطة", gm_detected_hint: "حدد التطبيقات لإيقافها مؤقتاً أثناء وضع اللعب.",
    gm_no_apps: "لم يتم اكتشاف تطبيقات ثقيلة حالياً.", gm_rules: "قواعد الأداء",
    gm_auto: "تفعيل تلقائي عند تشغيل لعبة", gm_power: "خطة الأداء العالي", gm_sleep: "منع السكون وقفل الشاشة",
    gm_surprise: "فاجئني!", gm_no_game: "لا توجد لعبة قيد التشغيل", gm_playing: "قيد اللعب:",
    launch_failed: "فشل تشغيل", game_closed: "تم الإغلاق.", played_suffix: "لعب", stores_word: "متاجر",
    set_general: "عام", set_appearance: "المظهر", set_library: "المكتبة", set_controller: "وحدة التحكم", set_about: "حول",
    set_language: "اللغة", set_language_hint: "لغة الواجهة.",
    hub_sub: "المحاكيات، Recomp Launcher، التخزين، مزامنة الحفظ و Moonlight / WoL.",
    hub_emulators: "المحاكيات و Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "التخزين والتنظيف",
    hub_savesync: "مزامنة الحفظ", hub_streaming: "البث و WoL",
  },
};

const I18N_EXTRA = {
  en: {
    nav_desktop: "Desktop", btn_uninstall: "Uninstall",
    quit_title: "Quit OmniPlay?", quit_stay: "Stay",
    quit_msg_saved: "Your library and settings are saved.",
    quit_msg_dl: "A download is in progress. Quitting now will stop active downloads.",
    welcome_title: "Welcome to OmniPlay",
    welcome_sub: "Every store, one Big Screen console library. Sign in right inside OmniPlay, install and play.",
    welcome_step1: "Connect Epic, GOG, Amazon, Steam or itch.io in one click — no terminal needed.",
    welcome_step2: "Your installed and owned games appear together with cover art.",
    welcome_step3: "Press Play or Install directly from your controller or keyboard.",
    welcome_connect: "Connect my stores", welcome_skip: "Skip, show my games",
    store_connected: "Connected", store_connect: "Connect", store_disconnect: "Disconnect",
    store_install_connect: "Install & connect", store_oneclick: "One-click setup",
    store_ready_signin: "Ready to sign in", store_local: "Local detect", store_not_detected: "Not detected",
    store_games_count: "games in library", btn_rescan_short: "Rescan",
    btn_details: "Details", btn_fetch_hd_art: "✨ Fetch HD covers",
    gd_playtime: "Playtime", gd_size: "Install size", gd_store_label: "Store",
    gd_path: "Install folder", gd_about: "About this game",
    gd_no_desc: "No description provided by this store yet.",
    gd_hltb: "HowLongToBeat", gd_hltb_main: "Main Story", gd_hltb_plus: "Main + Sides", gd_hltb_complete: "Completionist",
    gd_achievements: "Achievements", gd_screenshots: "Screenshots", gd_import_shot: "+ Import screenshot",
    free_prime_btn: "Prime Gaming ↗",
    nav_cloud: "Cloud Gaming", nav_free: "Free Games",
    power_sleep: "🌙 Sleep", power_restart: "🔄 Restart", power_shutdown: "⏻ Shut down",
    cloud_title: "☁️ Xbox Cloud Gaming (Game Pass)",
    cloud_sub: "Stream Game Pass Ultimate titles (plus free-to-play Fortnite) right inside OmniPlay with native controller support.",
    cloud_cta_title: "Play Xbox Game Pass instantly in the cloud",
    cloud_cta_sub: "Sign in with your Microsoft account inside OmniPlay's dedicated Cloud Gaming window — zero downloads required.",
    cloud_launch_btn: "▶ Open Xbox Cloud Gaming",
    cloud_quick_title: "Quick launch on Xbox Cloud",
    cloud_eco_title: "Detected Xbox PC / Cloud companions (Xodus, OpenXCloud, Greenlight)",
    cloud_eco_sub: "Xodus brings native PC Game Pass titles to Linux via GDK/Proton; OpenXCloud & Greenlight offer native WebRTC cloud clients.",
    free_title: "🎁 Weekly Free Games",
    free_sub: "Live free game drops from Epic Games Store — claim them before they expire.",
    switcher_title: "Quick Resume & Recent",
    row_lightweight: "Quick installs (< 10 GB)",
    ach_unlocked: "Unlocked", ach_locked: "Locked", ach_loading: "Loading achievements…",
    ach_of_players: "of players", ach_source_cache: "Cached",
    set_ra_title: "RetroAchievements (Emulation)",
    set_ra_hint: "Connect your RetroAchievements account (retroachievements.org/settings) to show achievements for emulated ROMs.",
    set_ra_user_ph: "RetroAchievements username", set_ra_key_ph: "Web API key",
    set_ra_key_saved_ph: "Saved (enter new key to replace)",
    set_ra_save: "Save credentials", set_ra_clear: "Clear",
    set_ra_configured: "Connected as", set_ra_not_configured: "Not configured yet.",
    set_ra_saved_toast: "RetroAchievements credentials saved.", set_ra_cleared_toast: "RetroAchievements credentials cleared.",
  },
  fr: {
    nav_desktop: "Bureau", btn_uninstall: "Désinstaller",
    quit_title: "Quitter OmniPlay ?", quit_stay: "Rester",
    quit_msg_saved: "Votre bibliothèque et vos paramètres sont enregistrés.",
    quit_msg_dl: "Un téléchargement est en cours. Quitter maintenant l'interrompra.",
    welcome_title: "Bienvenue dans OmniPlay",
    welcome_sub: "Tous vos stores dans une seule console Big Screen. Connectez-vous ici, installez et jouez.",
    welcome_step1: "Connectez Epic, GOG, Amazon, Steam ou itch.io en un clic — sans terminal.",
    welcome_step2: "Vos jeux installés et possédés apparaissent ensemble avec leurs jaquettes.",
    welcome_step3: "Appuyez sur Jouer ou Installer directement à la manette ou au clavier.",
    welcome_connect: "Connecter mes stores", welcome_skip: "Passer, voir mes jeux",
    store_connected: "Connecté", store_connect: "Connecter", store_disconnect: "Déconnecter",
    store_install_connect: "Installer et connecter", store_oneclick: "Installation 1 clic",
    store_ready_signin: "Prêt à se connecter", store_local: "Détection locale", store_not_detected: "Non détecté",
    store_games_count: "jeux dans la bibliothèque", btn_rescan_short: "Actualiser",
    btn_details: "Fiche du jeu", btn_fetch_hd_art: "✨ Jaquettes HD auto",
    gd_playtime: "Temps de jeu", gd_size: "Taille sur disque", gd_store_label: "Store",
    gd_path: "Dossier d'installation", gd_about: "À propos de ce jeu",
    gd_no_desc: "Aucune description fournie par ce store pour le moment.",
    gd_hltb: "HowLongToBeat", gd_hltb_main: "Histoire principale", gd_hltb_plus: "Histoire + Extras", gd_hltb_complete: "100 %",
    gd_achievements: "Succès", gd_screenshots: "Captures d'écran", gd_import_shot: "+ Importer une capture",
    free_prime_btn: "Prime Gaming ↗",
    nav_cloud: "Cloud Gaming", nav_free: "Jeux gratuits",
    power_sleep: "🌙 Veille", power_restart: "🔄 Redémarrer", power_shutdown: "⏻ Éteindre",
    cloud_title: "☁️ Xbox Cloud Gaming (Game Pass)",
    cloud_sub: "Jouez en streaming à Xbox Game Pass Ultimate (et Fortnite gratuitement) directement dans OmniPlay à la manette.",
    cloud_cta_title: "Jouez à Xbox Game Pass instantanément dans le cloud",
    cloud_cta_sub: "Connectez-vous à votre compte Microsoft dans la fenêtre dédiée d'OmniPlay — aucun téléchargement requis.",
    cloud_launch_btn: "▶ Lancer Xbox Cloud Gaming",
    cloud_quick_title: "Lancement rapide Xbox Cloud",
    cloud_eco_title: "Compagnons Xbox PC / Cloud détectés (Xodus, OpenXCloud, Greenlight)",
    cloud_eco_sub: "Xodus fait tourner PC Game Pass nativement sur Linux via GDK/Proton ; OpenXCloud et Greenlight sont des clients WebRTC natifs.",
    free_title: "🎁 Jeux gratuits de la semaine",
    free_sub: "Les jeux offerts en direct sur l'Epic Games Store — réclamez-les avant la fin de l'offre.",
    switcher_title: "Quick Resume & Récents",
    row_lightweight: "Jeux légers (< 10 Go)",
    ach_unlocked: "Débloqué", ach_locked: "Verrouillé", ach_loading: "Chargement des succès…",
    ach_of_players: "des joueurs", ach_source_cache: "En cache",
    set_ra_title: "RetroAchievements (Émulation)",
    set_ra_hint: "Connectez votre compte RetroAchievements (retroachievements.org/settings) pour afficher vos succès sur vos ROM émulées.",
    set_ra_user_ph: "Nom d'utilisateur RetroAchievements", set_ra_key_ph: "Clé Web API",
    set_ra_key_saved_ph: "Enregistrée (saisissez une nouvelle clé pour remplacer)",
    set_ra_save: "Enregistrer", set_ra_clear: "Effacer",
    set_ra_configured: "Connecté en tant que", set_ra_not_configured: "Non configuré.",
    set_ra_saved_toast: "Identifiants RetroAchievements enregistrés.", set_ra_cleared_toast: "Identifiants RetroAchievements effacés.",
  },
  es: {
    nav_desktop: "Escritorio", btn_uninstall: "Desinstalar",
    quit_title: "¿Salir de OmniPlay?", quit_stay: "Quedarse",
    quit_msg_saved: "Tu biblioteca y ajustes están guardados.",
    quit_msg_dl: "Hay una descarga en curso. Salir ahora la detendrá.",
    welcome_title: "Bienvenido a OmniPlay", welcome_sub: "Todas tus tiendas en una sola consola Big Screen.",
    welcome_step1: "Conecta Epic, GOG, Amazon, Steam o itch.io en un clic.",
    welcome_step2: "Tus juegos instalados y comprados aparecen juntos con sus carátulas.",
    welcome_step3: "Pulsa Jugar o Instalar directamente con tu mando o teclado.",
    welcome_connect: "Conectar mis tiendas", welcome_skip: "Omitir, ver mis juegos",
    store_connected: "Conectado", store_connect: "Conectar", store_disconnect: "Desconectar",
    store_install_connect: "Instalar y conectar", store_oneclick: "Configuración 1 clic",
    store_ready_signin: "Listo para iniciar sesión", store_local: "Detección local", store_not_detected: "No detectado",
    store_games_count: "juegos en biblioteca", btn_rescan_short: "Actualizar",
    ach_unlocked: "Desbloqueado", ach_locked: "Bloqueado", ach_loading: "Cargando logros…",
    ach_of_players: "de jugadores", ach_source_cache: "En caché",
    set_ra_title: "RetroAchievements (Emulación)",
    set_ra_hint: "Conecta tu cuenta de RetroAchievements (retroachievements.org/settings) para ver logros de tus ROM emuladas.",
    set_ra_user_ph: "Usuario de RetroAchievements", set_ra_key_ph: "Clave Web API",
    set_ra_key_saved_ph: "Guardada (introduce otra para reemplazar)",
    set_ra_save: "Guardar", set_ra_clear: "Borrar",
    set_ra_configured: "Conectado como", set_ra_not_configured: "Sin configurar.",
    set_ra_saved_toast: "Credenciales de RetroAchievements guardadas.", set_ra_cleared_toast: "Credenciales de RetroAchievements borradas.",
  },
  de: {
    nav_desktop: "Desktop", btn_uninstall: "Deinstallieren",
    quit_title: "OmniPlay beenden?", quit_stay: "Bleiben",
    quit_msg_saved: "Deine Bibliothek und Einstellungen sind gespeichert.",
    quit_msg_dl: "Ein Download läuft. Beim Beenden wird er abgebrochen.",
    welcome_title: "Willkommen bei OmniPlay", welcome_sub: "Alle Stores in einer Big-Screen-Konsole.",
    welcome_step1: "Verbinde Epic, GOG, Amazon, Steam oder itch.io mit einem Klick.",
    welcome_step2: "Deine installierten und gekauften Spiele erscheinen gemeinsam mit Covern.",
    welcome_step3: "Starte oder installiere direkt mit Controller oder Tastatur.",
    welcome_connect: "Stores verbinden", welcome_skip: "Überspringen",
    store_connected: "Verbunden", store_connect: "Verbinden", store_disconnect: "Trennen",
    store_install_connect: "Installieren & verbinden", store_oneclick: "1-Klick-Setup",
    store_ready_signin: "Bereit zur Anmeldung", store_local: "Lokal erkannt", store_not_detected: "Nicht erkannt",
    store_games_count: "Spiele in Bibliothek", btn_rescan_short: "Aktualisieren",
    ach_unlocked: "Freigeschaltet", ach_locked: "Gesperrt", ach_loading: "Erfolge werden geladen…",
    ach_of_players: "der Spieler", ach_source_cache: "Zwischengespeichert",
    set_ra_title: "RetroAchievements (Emulation)",
    set_ra_hint: "Verbinde dein RetroAchievements-Konto (retroachievements.org/settings), um Erfolge für emulierte ROMs anzuzeigen.",
    set_ra_user_ph: "RetroAchievements-Benutzername", set_ra_key_ph: "Web-API-Schlüssel",
    set_ra_key_saved_ph: "Gespeichert (neuen Schlüssel zum Ersetzen eingeben)",
    set_ra_save: "Speichern", set_ra_clear: "Löschen",
    set_ra_configured: "Verbunden als", set_ra_not_configured: "Noch nicht eingerichtet.",
    set_ra_saved_toast: "RetroAchievements-Zugangsdaten gespeichert.", set_ra_cleared_toast: "RetroAchievements-Zugangsdaten gelöscht.",
  },
  it: {
    nav_desktop: "Desktop", btn_uninstall: "Disinstalla",
    quit_title: "Uscire da OmniPlay?", quit_stay: "Resta",
    quit_msg_saved: "Libreria e impostazioni sono salvate.",
    quit_msg_dl: "Download in corso. Uscendo ora verrà interrotto.",
    welcome_title: "Benvenuto su OmniPlay", welcome_sub: "Tutti i tuoi store in un'unica console Big Screen.",
    welcome_step1: "Collega Epic, GOG, Amazon, Steam o itch.io in un clic.",
    welcome_step2: "I tuoi giochi installati e posseduti appaiono insieme con le copertine.",
    welcome_step3: "Premi Gioca o Installa dal controller o dalla tastiera.",
    welcome_connect: "Collega i miei store", welcome_skip: "Salta, mostra i giochi",
    store_connected: "Connesso", store_connect: "Connetti", store_disconnect: "Disconnetti",
    store_install_connect: "Installa e connetti", store_oneclick: "Configurazione 1 clic",
    store_ready_signin: "Pronto per accedere", store_local: "Rilevamento locale", store_not_detected: "Non rilevato",
    store_games_count: "giochi in libreria", btn_rescan_short: "Aggiorna",
    ach_unlocked: "Sbloccato", ach_locked: "Bloccato", ach_loading: "Caricamento obiettivi…",
    ach_of_players: "dei giocatori", ach_source_cache: "In cache",
    set_ra_title: "RetroAchievements (Emulazione)",
    set_ra_hint: "Collega il tuo account RetroAchievements (retroachievements.org/settings) per vedere gli obiettivi delle ROM emulate.",
    set_ra_user_ph: "Nome utente RetroAchievements", set_ra_key_ph: "Chiave Web API",
    set_ra_key_saved_ph: "Salvata (inserisci una nuova chiave per sostituirla)",
    set_ra_save: "Salva", set_ra_clear: "Cancella",
    set_ra_configured: "Connesso come", set_ra_not_configured: "Non configurato.",
    set_ra_saved_toast: "Credenziali RetroAchievements salvate.", set_ra_cleared_toast: "Credenziali RetroAchievements cancellate.",
  },
  pt: {
    nav_desktop: "Desktop", btn_uninstall: "Desinstalar",
    quit_title: "Sair do OmniPlay?", quit_stay: "Ficar",
    quit_msg_saved: "Sua biblioteca e definições estão salvas.",
    quit_msg_dl: "Um download está em andamento. Sair agora irá interrompê-lo.",
    welcome_title: "Bem-vindo ao OmniPlay", welcome_sub: "Todas as suas lojas em um console Big Screen.",
    welcome_step1: "Conecte Epic, GOG, Amazon, Steam ou itch.io em um clique.",
    welcome_step2: "Seus jogos instalados e comprados aparecem juntos com capas.",
    welcome_step3: "Pressione Jogar ou Instalar pelo controle ou teclado.",
    welcome_connect: "Conectar minhas lojas", welcome_skip: "Pular, ver meus jogos",
    store_connected: "Conectado", store_connect: "Conectar", store_disconnect: "Desconectar",
    store_install_connect: "Instalar e conectar", store_oneclick: "Setup 1 clique",
    store_ready_signin: "Pronto para entrar", store_local: "Detecção local", store_not_detected: "Não detectado",
    store_games_count: "jogos na biblioteca", btn_rescan_short: "Atualizar",
    ach_unlocked: "Desbloqueado", ach_locked: "Bloqueado", ach_loading: "Carregando conquistas…",
    ach_of_players: "dos jogadores", ach_source_cache: "Em cache",
    set_ra_title: "RetroAchievements (Emulação)",
    set_ra_hint: "Conecte sua conta RetroAchievements (retroachievements.org/settings) para ver conquistas de ROMs emuladas.",
    set_ra_user_ph: "Usuário RetroAchievements", set_ra_key_ph: "Chave Web API",
    set_ra_key_saved_ph: "Salva (digite uma nova chave para substituir)",
    set_ra_save: "Salvar", set_ra_clear: "Limpar",
    set_ra_configured: "Conectado como", set_ra_not_configured: "Ainda não configurado.",
    set_ra_saved_toast: "Credenciais do RetroAchievements salvas.", set_ra_cleared_toast: "Credenciais do RetroAchievements removidas.",
  },
  nl: {
    nav_desktop: "Bureaublad", btn_uninstall: "Verwijderen",
    quit_title: "OmniPlay sluiten?", quit_stay: "Blijven",
    quit_msg_saved: "Je bibliotheek en instellingen zijn opgeslagen.",
    quit_msg_dl: "Er loopt een download. Sluiten stopt deze download.",
    welcome_title: "Welkom bij OmniPlay", welcome_sub: "Alle winkels in één Big Screen-console.",
    welcome_step1: "Verbind Epic, GOG, Amazon, Steam of itch.io met één klik.",
    welcome_step2: "Je geïnstalleerde en gekochte games verschijnen samen met hoezen.",
    welcome_step3: "Druk op Spelen of Installeren met controller of toetsenbord.",
    welcome_connect: "Winkels verbinden", welcome_skip: "Overslaan",
    store_connected: "Verbonden", store_connect: "Verbinden", store_disconnect: "Ontkoppelen",
    store_install_connect: "Installeren & verbinden", store_oneclick: "1-klik setup",
    store_ready_signin: "Klaar om in te loggen", store_local: "Lokaal gedetecteerd", store_not_detected: "Niet gevonden",
    store_games_count: "games in bibliotheek", btn_rescan_short: "Vernieuwen",
    ach_unlocked: "Ontgrendeld", ach_locked: "Vergrendeld", ach_loading: "Prestaties laden…",
    ach_of_players: "van spelers", ach_source_cache: "Gecachet",
    set_ra_title: "RetroAchievements (Emulatie)",
    set_ra_hint: "Koppel je RetroAchievements-account (retroachievements.org/settings) om prestaties voor geëmuleerde ROM's te tonen.",
    set_ra_user_ph: "RetroAchievements-gebruikersnaam", set_ra_key_ph: "Web API-sleutel",
    set_ra_key_saved_ph: "Opgeslagen (voer een nieuwe sleutel in om te vervangen)",
    set_ra_save: "Opslaan", set_ra_clear: "Wissen",
    set_ra_configured: "Verbonden als", set_ra_not_configured: "Nog niet ingesteld.",
    set_ra_saved_toast: "RetroAchievements-gegevens opgeslagen.", set_ra_cleared_toast: "RetroAchievements-gegevens gewist.",
  },
  pl: {
    nav_desktop: "Pulpit", btn_uninstall: "Odinstaluj",
    quit_title: "Wyjść z OmniPlay?", quit_stay: "Zostań",
    quit_msg_saved: "Twoja biblioteka i ustawienia są zapisane.",
    quit_msg_dl: "Trwa pobieranie. Wyjście przerwie aktywne pobieranie.",
    welcome_title: "Witaj w OmniPlay", welcome_sub: "Wszystkie sklepy w jednej konsoli Big Screen.",
    welcome_step1: "Połącz Epic, GOG, Amazon, Steam lub itch.io jednym kliknięciem.",
    welcome_step2: "Zainstalowane i posiadane gry pojawiają się razem z okładkami.",
    welcome_step3: "Naciśnij Graj lub Zainstaluj padem albo klawiaturą.",
    welcome_connect: "Połącz sklepy", welcome_skip: "Pomiń",
    store_connected: "Połączono", store_connect: "Połącz", store_disconnect: "Rozłącz",
    store_install_connect: "Zainstaluj i połącz", store_oneclick: "Konfiguracja 1 klik",
    store_ready_signin: "Gotowe do logowania", store_local: "Lokalnie", store_not_detected: "Nie wykryto",
    store_games_count: "gier w bibliotece", btn_rescan_short: "Odśwież",
    ach_unlocked: "Odblokowane", ach_locked: "Zablokowane", ach_loading: "Ładowanie osiągnięć…",
    ach_of_players: "graczy", ach_source_cache: "Z pamięci podręcznej",
    set_ra_title: "RetroAchievements (Emulacja)",
    set_ra_hint: "Połącz konto RetroAchievements (retroachievements.org/settings), aby wyświetlać osiągnięcia dla emulowanych ROM-ów.",
    set_ra_user_ph: "Nazwa użytkownika RetroAchievements", set_ra_key_ph: "Klucz Web API",
    set_ra_key_saved_ph: "Zapisano (wpisz nowy klucz, aby zastąpić)",
    set_ra_save: "Zapisz", set_ra_clear: "Wyczyść",
    set_ra_configured: "Połączono jako", set_ra_not_configured: "Nie skonfigurowano.",
    set_ra_saved_toast: "Dane RetroAchievements zapisane.", set_ra_cleared_toast: "Dane RetroAchievements wyczyszczone.",
  },
  ru: {
    nav_desktop: "Рабочий стол", btn_uninstall: "Удалить",
    quit_title: "Выйти из OmniPlay?", quit_stay: "Остаться",
    quit_msg_saved: "Библиотека и настройки сохранены.",
    quit_msg_dl: "Идёт загрузка. Выход остановит активные загрузки.",
    welcome_title: "Добро пожаловать в OmniPlay", welcome_sub: "Все магазины в одной консоли Big Screen.",
    welcome_step1: "Подключите Epic, GOG, Amazon, Steam или itch.io в один клик.",
    welcome_step2: "Установленные и купленные игры отображаются вместе с обложками.",
    welcome_step3: "Нажмите Играть или Установить с геймпада или клавиатуры.",
    welcome_connect: "Подключить магазины", welcome_skip: "Пропустить",
    store_connected: "Подключено", store_connect: "Подключить", store_disconnect: "Отключить",
    store_install_connect: "Установить и войти", store_oneclick: "Установка в 1 клик",
    store_ready_signin: "Готово ко входу", store_local: "Локально", store_not_detected: "Не найдено",
    store_games_count: "игр в библиотеке", btn_rescan_short: "Обновить",
    ach_unlocked: "Открыто", ach_locked: "Закрыто", ach_loading: "Загрузка достижений…",
    ach_of_players: "игроков", ach_source_cache: "Из кэша",
    set_ra_title: "RetroAchievements (Эмуляция)",
    set_ra_hint: "Подключите аккаунт RetroAchievements (retroachievements.org/settings) для отображения достижений эмулируемых ROM.",
    set_ra_user_ph: "Имя пользователя RetroAchievements", set_ra_key_ph: "Ключ Web API",
    set_ra_key_saved_ph: "Сохранено (введите новый ключ для замены)",
    set_ra_save: "Сохранить", set_ra_clear: "Очистить",
    set_ra_configured: "Подключено как", set_ra_not_configured: "Не настроено.",
    set_ra_saved_toast: "Данные RetroAchievements сохранены.", set_ra_cleared_toast: "Данные RetroAchievements очищены.",
  },
  ja: {
    nav_desktop: "デスクトップ", btn_uninstall: "アンインストール",
    quit_title: "OmniPlayを終了しますか？", quit_stay: "キャンセル",
    quit_msg_saved: "ライブラリと設定は保存されています。",
    quit_msg_dl: "ダウンロード中です。終了すると中断されます。",
    welcome_title: "OmniPlayへようこそ", welcome_sub: "すべてのストアを1つのコンソール画面に統合。",
    welcome_step1: "Epic、GOG、Amazon、Steam、itch.ioをワンクリックで連携。",
    welcome_step2: "所有・インストール済みのゲームをアートワーク付きで一覧表示。",
    welcome_step3: "コントローラーやキーボードからそのままプレイ・インストール。",
    welcome_connect: "ストアを連携", welcome_skip: "スキップ",
    store_connected: "連携済み", store_connect: "連携する", store_disconnect: "連携解除",
    store_install_connect: "導入して連携", store_oneclick: "ワンクリック設定",
    store_ready_signin: "サインイン可能", store_local: "ローカル検出", store_not_detected: "未検出",
    store_games_count: "本のゲーム", btn_rescan_short: "再スキャン",
    ach_unlocked: "解除済み", ach_locked: "未解除", ach_loading: "実績を読み込み中…",
    ach_of_players: "のプレイヤー", ach_source_cache: "キャッシュ",
    set_ra_title: "RetroAchievements（エミュレーション）",
    set_ra_hint: "RetroAchievementsアカウント（retroachievements.org/settings）を連携すると、エミュレートROMの実績を表示できます。",
    set_ra_user_ph: "RetroAchievements ユーザー名", set_ra_key_ph: "Web API キー",
    set_ra_key_saved_ph: "保存済み（変更する場合は新しいキーを入力）",
    set_ra_save: "保存", set_ra_clear: "消去",
    set_ra_configured: "接続中:", set_ra_not_configured: "未設定",
    set_ra_saved_toast: "RetroAchievementsの認証情報を保存しました。", set_ra_cleared_toast: "RetroAchievementsの認証情報を消去しました。",
  },
  ko: {
    nav_desktop: "데스크톱", btn_uninstall: "제거",
    quit_title: "OmniPlay를 종료할까요?", quit_stay: "머무르기",
    quit_msg_saved: "라이브러리와 설정이 저장되었습니다.",
    quit_msg_dl: "다운로드가 진행 중입니다. 종료하면 중단됩니다.",
    welcome_title: "OmniPlay에 오신 것을 환영합니다", welcome_sub: "모든 스토어를 하나의 콘솔 라이브러리에.",
    welcome_step1: "Epic, GOG, Amazon, Steam, itch.io를 원클릭으로 연결하세요.",
    welcome_step2: "설치된 게임과 보유한 게임이 표지와 함께 표시됩니다.",
    welcome_step3: "컨트롤러나 키보드로 바로 플레이 또는 설치하세요.",
    welcome_connect: "스토어 연결", welcome_skip: "건너뛰기",
    store_connected: "연결됨", store_connect: "연결", store_disconnect: "연결 해제",
    store_install_connect: "설치 및 연결", store_oneclick: "원클릭 설정",
    store_ready_signin: "로그인 준비됨", store_local: "로컬 감지", store_not_detected: "감지 안 됨",
    store_games_count: "개의 게임", btn_rescan_short: "새로고침",
    ach_unlocked: "달성함", ach_locked: "잠김", ach_loading: "도전 과제 불러오는 중…",
    ach_of_players: "플레이어", ach_source_cache: "캐시됨",
    set_ra_title: "RetroAchievements (에뮬레이션)",
    set_ra_hint: "RetroAchievements 계정(retroachievements.org/settings)을 연결하여 에뮬레이션 ROM의 도전 과제를 표시합니다.",
    set_ra_user_ph: "RetroAchievements 사용자 이름", set_ra_key_ph: "Web API 키",
    set_ra_key_saved_ph: "저장됨 (새 키를 입력하면 교체)",
    set_ra_save: "저장", set_ra_clear: "지우기",
    set_ra_configured: "연결됨:", set_ra_not_configured: "설정되지 않음",
    set_ra_saved_toast: "RetroAchievements 자격 증명이 저장되었습니다.", set_ra_cleared_toast: "RetroAchievements 자격 증명이 삭제되었습니다.",
  },
  zh: {
    nav_desktop: "桌面模式", btn_uninstall: "卸载",
    quit_title: "退出 OmniPlay？", quit_stay: "留下",
    quit_msg_saved: "您的游戏库和设置已保存。",
    quit_msg_dl: "正在下载游戏，现在退出将中断下载。",
    welcome_title: "欢迎使用 OmniPlay", welcome_sub: "将所有商店汇聚于一个大屏主机界面。",
    welcome_step1: "一键连接 Epic、GOG、Amazon、Steam 或 itch.io。",
    welcome_step2: "已安装和已拥有的游戏将附带封面集中展示。",
    welcome_step3: "直接使用手柄或键盘启动或安装游戏。",
    welcome_connect: "连接我的商店", welcome_skip: "跳过，查看游戏",
    store_connected: "已连接", store_connect: "连接", store_disconnect: "断开",
    store_install_connect: "安装并连接", store_oneclick: "一键配置",
    store_ready_signin: "可登录", store_local: "本地检测", store_not_detected: "未检测到",
    store_games_count: "款游戏", btn_rescan_short: "刷新",
    ach_unlocked: "已解锁", ach_locked: "未解锁", ach_loading: "正在加载成就…",
    ach_of_players: "玩家", ach_source_cache: "已缓存",
    set_ra_title: "RetroAchievements（模拟器）",
    set_ra_hint: "连接您的 RetroAchievements 账户（retroachievements.org/settings）以显示模拟 ROM 的成就。",
    set_ra_user_ph: "RetroAchievements 用户名", set_ra_key_ph: "Web API 密钥",
    set_ra_key_saved_ph: "已保存（输入新密钥以替换）",
    set_ra_save: "保存", set_ra_clear: "清除",
    set_ra_configured: "已连接：", set_ra_not_configured: "尚未配置。",
    set_ra_saved_toast: "RetroAchievements 凭据已保存。", set_ra_cleared_toast: "RetroAchievements 凭据已清除。",
  },
  tr: {
    nav_desktop: "Masaüstü", btn_uninstall: "Kaldır",
    quit_title: "OmniPlay kapatılsın mı?", quit_stay: "Kal",
    quit_msg_saved: "Kütüphanen ve ayarların kaydedildi.",
    quit_msg_dl: "Bir indirme sürüyor. Şimdi kapatmak indirmeyi durdurur.",
    welcome_title: "OmniPlay'e Hoş Geldin", welcome_sub: "Tüm mağazalar tek bir konsol arayüzünde.",
    welcome_step1: "Epic, GOG, Amazon, Steam veya itch.io hesaplarını tek tıkla bağla.",
    welcome_step2: "Yüklü ve sahip olduğun oyunlar kapaklarıyla birlikte görünür.",
    welcome_step3: "Kontrolcü veya klavyeyle doğrudan Oyna veya Yükle.",
    welcome_connect: "Mağazalarımı bağla", welcome_skip: "Atla, oyunları göster",
    store_connected: "Bağlı", store_connect: "Bağlan", store_disconnect: "Bağlantıyı kes",
    store_install_connect: "Kur ve bağlan", store_oneclick: "Tek tık kurulum",
    store_ready_signin: "Giriş hazır", store_local: "Yerel algılama", store_not_detected: "Bulunamadı",
    store_games_count: "oyun", btn_rescan_short: "Yenile",
    ach_unlocked: "Açıldı", ach_locked: "Kilitli", ach_loading: "Başarımlar yükleniyor…",
    ach_of_players: "oyuncu", ach_source_cache: "Önbellekten",
    set_ra_title: "RetroAchievements (Emülasyon)",
    set_ra_hint: "Emüle edilmiş ROM başarımlarını görmek için RetroAchievements hesabınızı (retroachievements.org/settings) bağlayın.",
    set_ra_user_ph: "RetroAchievements kullanıcı adı", set_ra_key_ph: "Web API anahtarı",
    set_ra_key_saved_ph: "Kaydedildi (değiştirmek için yeni anahtar girin)",
    set_ra_save: "Kaydet", set_ra_clear: "Temizle",
    set_ra_configured: "Bağlandı:", set_ra_not_configured: "Henüz ayarlanmadı.",
    set_ra_saved_toast: "RetroAchievements bilgileri kaydedildi.", set_ra_cleared_toast: "RetroAchievements bilgileri temizlendi.",
  },
  ar: {
    nav_desktop: "سطح المكتب", btn_uninstall: "إلغاء التثبيت",
    quit_title: "الخروج من OmniPlay؟", quit_stay: "البقاء",
    quit_msg_saved: "تم حفظ مكتبتك وإعداداتك.",
    quit_msg_dl: "هناك تنزيل قيد التقدم. سيؤدي الخروج الآن إلى إيقافه.",
    welcome_title: "مرحباً بك في OmniPlay", welcome_sub: "كل متاجرك في واجهة جهاز ألعاب واحدة.",
    welcome_step1: "اربط Epic أو GOG أو Amazon أو Steam أو itch.io بنقرة واحدة.",
    welcome_step2: "تظهر ألعابك المثبتة والمملوكة مع أغلفتها.",
    welcome_step3: "اضغط العب أو تثبيت مباشرة بذراع التحكم أو لوحة المفاتيح.",
    welcome_connect: "ربط متاجري", welcome_skip: "تخطي، عرض ألعابي",
    store_connected: "متصل", store_connect: "اتصال", store_disconnect: "قطع الاتصال",
    store_install_connect: "تثبيت واتصال", store_oneclick: "إعداد بنقرة واحدة",
    store_ready_signin: "جاهز لتسجيل الدخول", store_local: "كشف محلي", store_not_detected: "غير مكتشف",
    store_games_count: "ألعاب في المكتبة", btn_rescan_short: "تحديث",
    ach_unlocked: "مفتوح", ach_locked: "مقفل", ach_loading: "جارٍ تحميل الإنجازات…",
    ach_of_players: "من اللاعبين", ach_source_cache: "من الذاكرة المؤقتة",
    set_ra_title: "RetroAchievements (المحاكي)",
    set_ra_hint: "اربط حساب RetroAchievements (retroachievements.org/settings) لعرض إنجازات ألعاب المحاكي.",
    set_ra_user_ph: "اسم مستخدم RetroAchievements", set_ra_key_ph: "مفتاح Web API",
    set_ra_key_saved_ph: "محفوظ (أدخل مفتاحاً جديداً للاستبدال)",
    set_ra_save: "حفظ", set_ra_clear: "مسح",
    set_ra_configured: "متصل باسم", set_ra_not_configured: "غير مُعد بعد.",
    set_ra_saved_toast: "تم حفظ بيانات RetroAchievements.", set_ra_cleared_toast: "تم مسح بيانات RetroAchievements.",
  },
};

function t(key) {
  const lang = settings?.language || "en";
  return (
    I18N[lang]?.[key] ||
    I18N_EXTRA[lang]?.[key] ||
    I18N.en[key] ||
    I18N_EXTRA.en[key] ||
    key
  );
}

const DEMO_GAMES = [
  {
    id: "steam:1145360",
    title: "Hades",
    store: "steam",
    store_id: "1145360",
    installed: true,
    playtime_minutes: 2540,
    developer: "Supergiant Games",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/library_hero.jpg",
    cover: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/library_600x900.jpg",
  },
  {
    id: "steam:367520",
    title: "Hollow Knight",
    store: "steam",
    store_id: "367520",
    installed: true,
    playtime_minutes: 1860,
    developer: "Team Cherry",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/library_hero.jpg",
    cover: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/library_600x900.jpg",
  },
  {
    id: "gog:1207664643",
    title: "The Witcher 3: Wild Hunt",
    store: "gog",
    store_id: "1207664643",
    installed: true,
    playtime_minutes: 4920,
    developer: "CD PROJEKT RED",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/292030/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/292030/library_hero.jpg",
  },
  {
    id: "epic:Control",
    title: "Control Ultimate Edition",
    store: "epic",
    store_id: "Control",
    installed: false,
    playtime_minutes: 310,
    developer: "Remedy Entertainment",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/870780/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/870780/library_hero.jpg",
  },
  {
    id: "steam:504230",
    title: "Celeste",
    store: "steam",
    store_id: "504230",
    installed: true,
    playtime_minutes: 980,
    developer: "Maddy Makes Games",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/504230/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/504230/library_hero.jpg",
  },
  {
    id: "amazon:amzn1.adg.product.demo",
    title: "Fallout: New Vegas",
    store: "amazon",
    store_id: "amzn1.adg.product.demo",
    installed: false,
    developer: "Obsidian Entertainment",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/22380/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/22380/library_hero.jpg",
  },
  {
    id: "itch:9901",
    title: "A Short Hike",
    store: "itch",
    store_id: "9901",
    installed: true,
    playtime_minutes: 145,
    developer: "adamgryu",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/1055540/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/1055540/library_hero.jpg",
  },
  {
    id: "manual:openmw",
    title: "Morrowind (OpenMW)",
    store: "manual",
    installed: true,
    playtime_minutes: 620,
    developer: "DRM-free / OpenMW",
  },
];

const DEMO_STORES = [
  { id: "steam", label: "Steam", integration: "full", state: "connected", signed_in: true, engine_installed: true, games: 3, action: "rescan", supports_api_key: true, has_api_key: false, detail: "Installed Steam games are detected automatically. Add a Steam Web API key to also see owned games." },
  { id: "epic", label: "Epic Games", integration: "full", state: "backend-missing", signed_in: false, engine_installed: false, backend_tool: "legendary", games: 1, action: "connect", supports_api_key: false, has_api_key: false, detail: "One click to connect: OmniPlay installs Legendary and opens the Epic Games sign-in window." },
  { id: "gog", label: "GOG", integration: "full", state: "connected", signed_in: true, username: "DemoPlayer", engine_installed: true, backend_tool: "gogdl", games: 1, action: "disconnect", supports_api_key: false, has_api_key: false, detail: "Connected as DemoPlayer. Games install and launch right inside OmniPlay." },
  { id: "amazon", label: "Amazon Prime Gaming", integration: "full", state: "ready", signed_in: false, engine_installed: true, backend_tool: "nile", games: 1, action: "connect", supports_api_key: false, has_api_key: false, detail: "Sign in to Amazon Prime Gaming directly inside OmniPlay to sync, install and launch your games." },
  { id: "itch", label: "itch.io", integration: "full", state: "connected", signed_in: false, engine_installed: true, games: 1, action: "rescan", supports_api_key: true, has_api_key: false, detail: "Installed itch.io games are detected automatically. Add an itch.io API key to also list owned games." },
  { id: "ea", label: "EA app", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "ubisoft", label: "Ubisoft Connect", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "xbox", label: "Xbox", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "battlenet", label: "Battle.net", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "manual", label: "Manual", integration: "full", state: "manual", signed_in: false, engine_installed: true, games: 1, action: "add-manual", supports_api_key: false, has_api_key: false, detail: "Browse for any executable or drag & drop games right onto OmniPlay." },
];

// Full feature catalog — every core module is represented here.
const ADVANCED_FEATURES = [
  ["Stores & library", [
    ["Steam local & owned", "steam", "working", "Scans Steam libraries automatically; optional Web API key adds owned games.", "stores"],
    ["Steam owned games", "steam_owned", "working", "Fetches owned-but-not-installed Steam games with your Steam Web API key.", "stores"],
    ["Invisible Steam & SteamCMD", "steam_client", "working", "Runs the official Steam client silently in the background for DRM/Steamworks games, tracks install progress, and supports optional SteamCMD downloads.", "settings"],
    ["Backend engine installer", "backend_install", "working", "Downloads official Legendary/gogdl/Nile binaries into OmniPlay, SHA-256 verified.", "stores"],
    ["Epic / GOG / Amazon backends", "backends", "working", "In-app WebView sign-in, JSON libraries with covers, in-app downloads, and Proton/umu launch.", "stores"],
    ["Stores overview", "stores", "working", "Honest connection status, real SVG brand logos, one-click sign-in and account management.", "stores"],
    ["itch.io library", "itch", "working", "Installed games read from the official app; owned library with your API key.", "stores"],
    ["Store platform availability", "platform", "working", "Microsoft Store and PC Game Pass on Windows; Xbox Cloud Gaming on other systems; other Windows launchers through compatibility tools.", "stores"],
    ["Detect-only stores", "detect", "working", "EA, Ubisoft, Xbox, Battle.net: installed games detected, official client hand-off.", "stores"],
    ["Manual games & OS import", "manual", "working", "Native file picker, drag & drop, and 1-click OS shortcut import.", "stores"],
    ["Artwork search & local cache", "artwork", "working", "Free real cover/hero search (Steam Store + SteamGridDB) and custom image import in Game Settings.", "game-settings"],
    ["Persisted configuration", "config", "working", "App configuration, install folder, API keys, and per-game launch options saved on disk.", "settings"],
    ["Cover art & ProtonDB", "metadata", "working", "Steam/Epic/GOG/Amazon artwork + live ProtonDB compatibility lookup.", "game-settings"],
    ["Smart collections & duplicates", "collections", "working", "Automatic multi-store duplicate merging + Unplayed / Installed / Favorites views.", "settings"],
    ["Edition comparison", "editions", "logic", "Compare editions across stores before buying twice."],
    ["Library page export", "export", "logic", "Shareable HTML library page and release reminders (CLI export)."],
    ["Import Playnite / Heroic", "extras", "logic", "Import parsers for Playnite and Heroic libraries."],
  ]],
  ["Playing", [
    ["Gaming Mode & Quick Console", "gaming_mode", "working", "Reversible High Performance power plan, sleep inhibitor, opt-in background app pausing, and live telemetry.", "quick"],
    ["Play / launch profiles", "launch", "working", "Native, store URI hand-off, Proton/umu, Wine and macOS wrapper profiles."],
    ["Launch diagnostics", "launch_status", "working", "Tells real launch failures apart from normal Wine/Proton startup output and keeps tracking games started by forking launchers."],
    ["Epic launch routing", "epic_launch", "working", "Starts Epic games through the Epic Games Launcher on Windows when it is installed, resolves Legendary paths case-insensitively, follows the game process after a launcher hands off, and records redacted launch diagnostics."],
    ["Wine prefix maintenance", "wine_compat", "working", "Installs Epic prerequisites into each prefix once, detects prefixes prepared by another Wine/Proton build, resets prefixes after backing them up, and names missing DLLs from diagnostic launches."],
    ["Launch log viewer", "launch_log", "working", "Captures stdout/stderr of each launch into per-game logs, viewable from Game Detail or the View log action on launch failures."],
    ["Per-game settings & upscaling", "upscale", "working", "GameMode, MangoHud, gamescope FSR, OptiScaler with anti-cheat warning.", "game-settings"],
    ["Proton builds", "proton", "working", "Steam and custom builds detected, GE-Proton preferred, umu-launcher when present.", "settings"],
    ["GE-Proton download", "geproton", "working", "One-click download & install of latest GE-Proton in Settings → Proton.", "settings"],
    ["Compatibility tool manager", "runners", "working", "Linux: detect Proton/Wine builds (Steam, GE-Proton, Heroic, Lutris, system Wine), install or remove GE-Proton releases with checksum verification, global and per-game runner choice, shader cache sizes and cleanup.", "settings"],
    ["Proton health / rollback", "proton_health", "logic", "Repeated crashes on a new Proton build trigger rollback to the working one."],
    ["Anti-cheat status", "anticheat", "logic", "Linux anti-cheat compatibility shown before launch; never circumvention."],
    ["Community fixes", "fixes", "logic", "Reversible FPS unlocks, ultrawide and Proton tweaks."],
    ["FPS overlay", "overlay", "working", "MangoHud toggle per game in Game Settings."],
    ["Game mode & captures", "gamemode", "working", "Feral GameMode toggle per game in Game Settings."],
    ["Instant resume", "suspend", "logic", "Honest per platform: suspend on Linux handhelds, relaunch-only on Windows/macOS."],
    ["Guides & maps overlay", "guides", "logic", "Your bookmarks and guide files, ordered for the overlay."],
    ["Spectator mode", "spectator", "logic", "Watch-only guests, promotable to co-op input."],
    ["ROM library", "rom_library", "working", "Your ROM folders in the unified library with system badges, emulator detection (RetroArch cores, Dolphin, PCSX2, DuckStation, PPSSPP, melonDS, Flatpak), libretro box art and BIOS checks.", "tools"],
    ["Emulators & Switch 1", "emulators", "working", "Switch 1 (Ryujinx, Eden, Citron, Sudachi, Suyu, Torzu, Yuzu) + multi-console ROM scanner & direct launch.", "tools"],
    ["Recomp Launcher", "recomp", "working", "Integrated launcher for static recompilations (Zelda64Recomp, UnleashedRecomp, Ship of Harkinian, OpenGOAL, SM64…).", "tools"],
    ["Controller remapping & glyphs", "controllers", "working", "Auto Xbox/PlayStation/Nintendo glyphs, UI sounds, deadzone, remapping & rumble.", "settings"],
    ["Graphics recommendations", "graphics", "logic", "Recommended settings per game and machine."],
  ]],
  ["Saves, sync and streaming", [
    ["Epic & GOG Cloud Saves", "cloud_saves", "working", "Automatic pre-launch and post-exit cloud save sync for Epic (Legendary) and GOG (gogdl) with conflict prompts and local backups."],
    ["Universal Save Sync", "savesync", "working", "Snapshot game save folders to your NAS / Nextcloud / USB folder in Console Hub → Save Sync.", "tools"],
    ["Transfer between Ally and PC", "transfer", "logic", "Resume-aware LAN transfer planning; files move, licenses never do."],
    ["Stream & Wake-on-LAN", "streaming", "working", "Wake your host PC (WoL) and launch Moonlight stream in Console Hub → Streaming.", "tools"],
    ["Dedicated servers on my NAS", "servers", "logic", "Docker Compose generation for Minecraft, Valheim, Terraria, Factorio, Palworld."],
    ["LAN party & family library", "lanparty", "logic", "Common games across peers ranked by readiness."],
    ["Downloads & updates queue", "downloads", "working", "Live in-app downloads with progress bar, speed, ETA and cancel.", "downloads"],
    ["Mods", "mods", "logic", "Workshop/Nexus/manual tracking, load order, file-conflict detection."],
  ]],
  ["Profiles, stats and fun", [
    ["Profiles & kids mode", "profiles", "logic", "Living-room profiles, kids mode, screen-time limits."],
    ["User profiles & parental controls", "users", "working", "Multiple profiles with per-profile favorites and preferences, child profiles with allowed games, age limits, daily play-time limits, play hours, and an admin PIN."],
    ["Admin PIN protection", "pin_guard", "working", "Wrong admin PIN attempts are limited with a lockout that grows after repeated failures and survives restarts; the PIN is stored as a salted Argon2id hash."],
    ["Playtime & achievements", "stats", "working", "Real session playtime tracked automatically when your game exits."],
    ["HowLongToBeat", "hltb", "working", "Main story, Main + Sides, and Completionist time-to-beat cached per game in Game Detail."],
    ["Achievements", "achievements", "working", "Steam, GOG, Epic Games, and RetroAchievements (emulated ROMs) with icons, rarity percentages, and offline caching in Game Detail."],
    ["Screenshot gallery", "screenshots", "working", "Per-game local screenshot gallery (Steam, OmniPlay captures, game folders) with fullscreen lightbox."],
    ["Playtime tracking", "playtime", "working", "Local session history persisted per game."],
    ["Playtime statistics", "sessions", "working", "Stats page with total and per-game playtime, daily charts, streaks and a monthly recap."],
    ["Wishlist, prices & free games", "wishlist", "logic", "Best price, historical low, alerts, free-game claim deadlines."],
    ["Random pick (Surprise Me!)", "shuffle", "working", "Pick a random game in 1 click from the Quick Console panel.", "quick"],
    ["Gaming journal", "journal", "logic", "Sessions, notes, streaks, Markdown export. Local only."],
    ["Annual Wrapped recap", "wrapped", "logic", "Your year in games, plus community translation pack validation."],
    ["Soundtracks & artbooks", "media_extras", "logic", "Extras grouped per game."],
    ["Ambient lighting & phone screen", "ambience", "logic", "Hue/WLED/Nanoleaf color logic and phone second-screen model."],
  ]],
  ["System", [
    ["Handheld battery & performance", "handheld", "working", "Live battery, power profile and free storage telemetry in Quick Console.", "quick"],
    ["Handheld TDP, paddles & gyro", "handheld_hw", "working", "Opt-in per-watt APU TDP (7–30 W on ROG Ally X), M1/M2 back paddles and gyro aim.", "quick"],
    ["Storage & Disk cleanup", "cleanup", "working", "Storage breakdown by game + 1-click orphan Proton prefix cleanup in Console Hub.", "tools"],
    ["Themes", "themes", "working", "Accent themes and accessibility text scaling in Settings → Appearance.", "settings"],
    ["Automatic updates", "updates", "working", "Signed OTA updates from GitHub Releases, stable/prerelease channels.", "updates"],
  ]],
];

const _navLang = (navigator.language || "en").toLowerCase().slice(0, 2);
const DEFAULT_LANG = I18N[_navLang] ? _navLang : "en";

const SETTINGS_DEFAULTS = {
  language: DEFAULT_LANG,
  bigPicture: true,
  fastColdStart: true,
  handheldScale: "auto",
  overlayCombo: "view_plus_menu",
  navHaptics: true,
  oskEnabled: true,
  startFullscreen: true,
  confirmQuit: true,
  advancedDefault: false,
  theme: "green",
  tileSize: "standard",
  backdrop: true,
  animations: true,
  showClock: true,
  scanFolders: [],
  hideNotInstalled: false,
  onlyPlayable: false,
  mergeDupes: true,
  glyphs: "auto",
  uiSounds: true,
  downloadDir: "",
  downloadLimit: 0,
  downloadParallel: 2,
  downloadPausePlay: true,
  deadzone: 0.5,
  mapping: { a: "play", b: "back", x: "favorite", y: "settings" },
  protonDefault: "",
  umu: true,
};

let settings = {
  ...SETTINGS_DEFAULTS,
  ...JSON.parse(localStorage.getItem("omniplay-settings") || "{}"),
  mapping: {
    ...SETTINGS_DEFAULTS.mapping,
    ...(JSON.parse(localStorage.getItem("omniplay-settings") || "{}").mapping || {}),
  },
};

function saveSettings() {
  localStorage.setItem("omniplay-settings", JSON.stringify(settings));
}

let games = [];
let storeStatuses = [];
let scanErrors = [];
let rustConfig = null;
let detectedProtons = [];
let runnerInventory = null;
const activeDownloads = new Map(); // id -> { id, title, store, status, percent, eta, speed, message }
const protonDbCache = new Map(); // appid -> { tier, total_reports }

let section = "recent"; // recent | installed | favorites | all | unplayed
let filter = "all";
let searchText = "";
let advanced = localStorage.getItem("omniplay-advanced") === "1";
if (localStorage.getItem("omniplay-advanced") === null && settings.advancedDefault) {
  advanced = true;
}
let focusIndex = 0;
let focusRow = 0;
let textScaleIndex = Number(localStorage.getItem("omniplay-text-scale") || 0);

const favorites = new Set(JSON.parse(localStorage.getItem("omniplay-favorites") || "[]"));
const recent = JSON.parse(localStorage.getItem("omniplay-recent") || "[]");
const gameSettings = JSON.parse(localStorage.getItem("omniplay-game-settings") || "{}");
const localPlay = JSON.parse(localStorage.getItem("omniplay-local-play") || "{}");

let toastTimer = null;
function toast(message, isError = false) {
  const box = document.getElementById("toast");
  box.textContent = message;
  box.classList.toggle("error", !!isError);
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, isError ? 13000 : 7000);
}

// Error toast with a "View log" action that opens the launch log viewer.
function toastLaunchFailure(message, gameId) {
  toast(message, true);
  if (!gameId) return;
  const box = document.getElementById("toast");
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "toast-action";
  btn.id = "toast-view-log";
  btn.textContent = "View log";
  btn.addEventListener("click", () => {
    box.hidden = true;
    openLaunchLog(gameId);
  });
  box.appendChild(btn);
  const text = String(message ?? "");
  if (
    text.includes("Install GE-Proton in Settings → Proton") ||
    text.includes("Select an installed Proton build in Settings → Proton")
  ) {
    const protonBtn = document.createElement("button");
    protonBtn.type = "button";
    protonBtn.className = "toast-action";
    protonBtn.id = "toast-open-proton";
    protonBtn.textContent = settings.language === "fr" ? "Ouvrir Paramètres → Proton" : "Open Settings → Proton";
    protonBtn.addEventListener("click", openProtonSettings);
    box.appendChild(protonBtn);
  }
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, 20000);
}

function openProtonSettings() {
  // Go through the normal Settings button so parental controls apply.
  document.getElementById("guide-settings").click();
  if (document.getElementById("settings").hidden) return;
  document.getElementById("toast").hidden = true;
  clearTimeout(toastTimer);
  document.querySelector('#settings-nav button[data-cat="proton"]')?.click();
  refreshRunnerManager();
  document.getElementById("set-install-ge")?.focus();
}

function escapeHtml(text) {
  return String(text ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function downloadsInProgress() {
  for (const d of activeDownloads.values()) {
    if (d.status === "downloading") return true;
  }
  return false;
}

function formatPlaytime(mins) {
  if (!mins || mins <= 0) return "";
  if (mins < 60) return `${mins}m`;
  const h = (mins / 60).toFixed(mins >= 600 ? 0 : 1);
  return `${h}h ${t("played_suffix")}`;
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return "";
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) return `${gb.toFixed(1)} GB`;
  return `${Math.round(bytes / (1024 * 1024))} MB`;
}

function safeArtUrl(url) {
  if (!url || typeof url !== "string") return "";
  const u = url.trim();
  if (!/^(https?:|file:|asset:)/i.test(u)) return "";
  if (/[\u0000-\u001f\u007f"'()\\]/.test(u)) return "";
  return u;
}

function gameArt(game, kind = "card") {
  const raw = kind === "hero"
    ? (game.hero || game.banner || game.cover || "")
    : (game.banner || game.cover || game.hero || "");
  return safeArtUrl(raw);
}

function applyI18n() {
  const lang = settings.language || "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    el.textContent = t(key);
  });
  const searchEl = document.getElementById("search");
  if (searchEl) searchEl.placeholder = t("search_ph");
}

// ---- Fast cold start cache & Sleep/Resume robustness ----------------

const LIBRARY_CACHE_KEY = "omniplay-library-cache-v1";
let resumeSuppressUntil = 0;
let lastHeartbeatAt = Date.now();
let detectedHandheldProfile = null;

function dismissColdSplash() {
  const el = document.getElementById("cold-splash");
  if (!el || el.classList.contains("done")) return;
  el.classList.add("done");
  setTimeout(() => { el.hidden = true; }, 260);
}

function readCachedLibrary() {
  if (!settings.fastColdStart) return null;
  try {
    const raw = localStorage.getItem(LIBRARY_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed?.games) && parsed.games.length > 0) return parsed;
  } catch { /* ignore corrupt cache */ }
  return null;
}

function writeCachedLibrary(list) {
  if (!settings.fastColdStart || !Array.isArray(list) || !list.length) return;
  try {
    const compact = list.slice(0, 400).map((g) => ({
      id: g.id,
      title: g.title,
      store: g.store,
      installed: !!g.installed,
      cover: g.cover || null,
      hero: g.hero || null,
      banner: g.banner || null,
      developer: g.developer || null,
      last_played: g.last_played || null,
      playtime_minutes: g.playtime_minutes || 0,
      install_size: g.install_size || null,
      favorite: !!g.favorite,
    }));
    localStorage.setItem(LIBRARY_CACHE_KEY, JSON.stringify({ ts: Date.now(), games: compact }));
  } catch { /* ignore quota errors */ }
}

function handleSystemResume(reason) {
  // Suppress transient network/IPC errors for 4s right after Modern Standby wake
  resumeSuppressUntil = Date.now() + 4000;
  lastHeartbeatAt = Date.now();
  // Clear stale gamepad edge state so no ghost button press fires on wake
  if (typeof prevButtons !== "undefined" && prevButtons && typeof prevButtons.clear === "function") {
    prevButtons.clear();
  }
  // Re-poll gamepads cleanly and silently refresh telemetry / running game state
  try {
    if (navigator.getGamepads) navigator.getGamepads();
  } catch { /* ignore */ }
  if (typeof refreshQuickTelemetry === "function") {
    const qp = document.getElementById("quick-panel");
    if (qp && !qp.hidden) refreshQuickTelemetry().catch(() => {});
  }
  if (invoke && typeof pollRunningGame === "function") {
    pollRunningGame().catch(() => {});
  }
}

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") {
    handleSystemResume("visibility");
  }
});
window.addEventListener("online", () => handleSystemResume("online"));
window.addEventListener("focus", () => {
  const now = Date.now();
  if (now - lastHeartbeatAt > 15000) {
    handleSystemResume("focus-gap");
  }
  lastHeartbeatAt = now;
});
setInterval(() => {
  const now = Date.now();
  if (now - lastHeartbeatAt > 15000) {
    handleSystemResume("clock-jump");
  }
  lastHeartbeatAt = now;
}, 5000);

let hostOs = (() => {
  const nav = typeof navigator !== "undefined" ? navigator : {};
  const ua = String(nav.userAgentData?.platform || nav.platform || nav.userAgent || "");
  if (/win/i.test(ua)) return "windows";
  if (/mac/i.test(ua)) return "macos";
  return "linux";
})();

function isHostWindows() {
  return hostOs === "windows";
}

function isMicrosoftStoreGame(item) {
  if (!item || item.isStoreTile) return false;
  if (item.store === "xbox" || String(item.id || "").toLowerCase().startsWith("xbox:")) return true;
  const launch = item.launch || {};
  const targets = [item.executable, item.install_dir, launch.uri, launch.program, launch.wrapper]
    .filter((v) => typeof v === "string" && v);
  if (Array.isArray(launch.args)) {
    for (const arg of launch.args) {
      if (/^(ms-windows-store|xbox:\/\/|msxbox:\/\/|shell:appsfolder)/i.test(String(arg))) targets.push(String(arg));
    }
  }
  return targets.some((value) => {
    const v = value.trim().split(String.fromCharCode(92)).join("/").toLowerCase();
    return /^(ms-windows-store:\/\/|ms-windows-store-web:\/\/|xbox:\/\/|msxbox:\/\/|shell:appsfolder)/.test(v)
      || v.split("/").some((part) => part === "windowsapps" || part === "modifiablewindowsapps")
      || /\.(appx|appxbundle|msix|msixbundle)$/.test(v);
  });
}

function windowsOnlyGame(item) {
  return !isHostWindows() && isMicrosoftStoreGame(item);
}

function isXboxCloudUrl(url) {
  if (typeof url !== "string") return false;
  try {
    const parsed = new URL(url);
    return parsed.protocol === "https:" && parsed.hostname === "www.xbox.com"
      && !parsed.port && !parsed.username && !parsed.password
      && (parsed.pathname === "/play" || parsed.pathname.startsWith("/play/"));
  } catch {
    return false;
  }
}

function xboxCloudUrlFor(item) {
  if (!isMicrosoftStoreGame(item)) return null;
  if (item.launch?.kind === "store-uri" && isXboxCloudUrl(item.launch.uri)) return item.launch.uri;
  const key = (value) => String(value || "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  let title = key(item.title);
  if (title === "seaofthieves2024edition") title = "seaofthieves";
  for (const [name, url] of CLOUD_QUICK_TITLES) {
    const parts = url.split("/");
    if (parts.length < 7) continue;
    if (key(name.split(" (")[0]) === title
        || String(item.store_id || "").toUpperCase() === parts[6]) {
      return isXboxCloudUrl(url) ? url : null;
    }
  }
  return null;
}

function windowsOnlyLabel(item) {
  return xboxCloudUrlFor(item) ? "Windows only, cloud available" : "Windows only";
}

function windowsOnlyDescription(item) {
  return xboxCloudUrlFor(item)
    ? "Microsoft Store and PC Game Pass games can only be installed on Windows. This game is available on Xbox Cloud Gaming."
    : "Microsoft Store and PC Game Pass games can only be installed and played on Windows.";
}

function isPlayableOnHost(item) {
  return !windowsOnlyGame(item) || !!xboxCloudUrlFor(item);
}

function applyPlatformAction(button, item) {
  const restricted = windowsOnlyGame(item);
  button.disabled = restricted && !xboxCloudUrlFor(item);
  if (restricted) {
    button.title = windowsOnlyDescription(item);
    button.textContent = xboxCloudUrlFor(item) ? "▶ Play in the cloud" : "Windows only";
  } else if (button.dataset.platformRestricted) {
    button.removeAttribute("title");
  }
  if (restricted) button.dataset.platformRestricted = "1";
  else delete button.dataset.platformRestricted;
}

async function playWindowsOnlyGame(item) {
  const url = xboxCloudUrlFor(item);
  if (url) await launchXboxCloud(url);
  else toast(windowsOnlyDescription(item), true);
}

function setOnlyPlayable(enabled) {
  settings.onlyPlayable = !!enabled;
  saveSettings();
  const checkbox = document.getElementById("set-only-playable");
  if (checkbox) checkbox.checked = settings.onlyPlayable;
  focusRow = 0;
  focusIndex = 0;
  render();
}

function applyPlatformNotices() {
  document.querySelectorAll("[data-non-windows]").forEach((el) => {
    el.hidden = isHostWindows();
  });
}


// ---- Library loading ------------------------------------------------

async function loadLibrary(refresh = false) {
  if (invoke) {
    try {
      const report = await invoke("scan_report", {
        extraFolders: settings.scanFolders,
        refresh,
      });
      if (report.os) hostOs = report.os;
      games = report.games || [];
      storeStatuses = report.stores || [];
      scanErrors = report.errors || [];
      writeCachedLibrary(games);
    } catch (e) {
      if (!games.length) {
        games = DEMO_GAMES;
        storeStatuses = DEMO_STORES;
      }
      if (Date.now() > resumeSuppressUntil) toast(`Library scan failed: ${e}`);
    }
  } else {
    games = DEMO_GAMES;
    storeStatuses = DEMO_STORES;
  }
  applyPlatformNotices();
  render();
  dismissColdSplash();
  if (!document.getElementById("stores").hidden) renderStores();
  if (invoke && !autoArtTriggered && games.some((g) => !g.cover || !g.hero || !g.banner)) {
    autoArtTriggered = true;
    invoke("auto_fetch_artwork", { maxGames: 24 }).catch(() => {});
  }
}

function searched(list) {
  let out = list;
  if (settings.mergeDupes) {
    const byKey = new Map();
    for (const g of out) {
      const key = g.title.toLowerCase().replace(/[^a-z0-9]/g, "");
      const prev = byKey.get(key);
      if (!prev) {
        byKey.set(key, { ...g, dupStores: [g.store] });
      } else {
        const dupStores = [...new Set([...(prev.dupStores || [prev.store]), g.store])];
        // Prefer installed copy, or copy with artwork.
        let pick = g.installed && !prev.installed ? g : prev;
        // Keep a copy that runs on this operating system as the primary one.
        if (windowsOnlyGame(prev) !== windowsOnlyGame(g)) {
          pick = windowsOnlyGame(prev) ? g : prev;
        }
        byKey.set(key, { ...pick, dupStores });
      }
    }
    out = [...byKey.values()];
  }
  if (settings.hideNotInstalled) {
    out = out.filter((g) => g.installed);
  }
  if (!isHostWindows() && settings.onlyPlayable) {
    out = out.filter(isPlayableOnHost);
  }
  if (filter !== "all") {
    out = out.filter((g) => g.store === filter || (g.dupStores && g.dupStores.includes(filter)));
  }
  const q = searchText.trim().toLowerCase();
  if (q) {
    out = out.filter(
      (g) =>
        g.title.toLowerCase().includes(q) ||
        (g.developer && g.developer.toLowerCase().includes(q)) ||
        (STORE_LABELS[g.store] || g.store).toLowerCase().includes(q)
    );
  }
  return out;
}

function homeRows() {
  const pool = searched(games);
  const rows = [];
  const recentOrder = (a, b) => {
    const la = a.last_played || (recent.indexOf(a.id) >= 0 ? 1e12 - recent.indexOf(a.id) : 0);
    const lb = b.last_played || (recent.indexOf(b.id) >= 0 ? 1e12 - recent.indexOf(b.id) : 0);
    return lb - la;
  };
  const cont = pool
    .filter((g) => g.installed || recent.includes(g.id) || g.last_played)
    .sort(recentOrder)
    .slice(0, 14);
  if (cont.length) rows.push({ id: "continue", title: t("row_continue"), items: cont });

  const favs = pool.filter((g) => favorites.has(g.id) || g.favorite);
  if (favs.length) rows.push({ id: "favorites", title: t("row_favorites"), items: favs });

  const notInstalled = pool.filter((g) => !g.installed && !windowsOnlyGame(g));
  if (notInstalled.length) {
    rows.push({ id: "ready", title: t("row_ready"), items: notInstalled.slice(0, 20) });
  }
  const windowsOnly = pool.filter((g) => !g.installed && windowsOnlyGame(g));
  if (windowsOnly.length) {
    rows.push({ id: "windows-only", title: "Windows-only games", items: windowsOnly });
  }

  const lightweight = pool.filter(
    (g) => g.install_size && g.install_size > 0 && g.install_size < 10 * 1024 * 1024 * 1024
  );
  if (lightweight.length >= 2) {
    rows.push({ id: "lightweight", title: t("row_lightweight"), items: lightweight.slice(0, 14) });
  }

  const allSorted = [...pool].sort((a, b) => a.title.localeCompare(b.title));
  if (allSorted.length && !cont.length) {
    rows.push({ id: "library", title: t("row_library"), items: allSorted });
  }

  // Stores quick-access row
  const storeCards = (storeStatuses.length ? storeStatuses : DEMO_STORES)
    .filter((s) => s.integration === "full" || s.games > 0)
    .map((s) => ({
      isStoreTile: true,
      id: `store-tile:${s.id}`,
      store: s.id,
      title: s.label,
      subtitle: `${s.games}`,
    }));
  if (storeCards.length && !searchText.trim()) {
    rows.push({ id: "stores", title: t("row_stores"), items: storeCards });
  }
  return rows;
}

function visibleGames() {
  const pool = searched(games);
  if (section === "installed") return pool.filter((g) => g.installed);
  if (section === "favorites") return pool.filter((g) => favorites.has(g.id) || g.favorite);
  if (section === "unplayed") return pool.filter((g) => !g.playtime_minutes && !localPlay[g.id]);
  return pool;
}

function focusedItem() {
  if (section === "recent") {
    const rows = homeRows();
    const row = rows[focusRow] || rows[0];
    if (!row) return null;
    return row.items[focusIndex] || row.items[0] || null;
  }
  const list = visibleGames();
  return list[focusIndex] || list[0] || null;
}

// ---- Rendering ------------------------------------------------------

function renderSections() {
  const nav = document.getElementById("sections");
  const tabs = [
    ["recent", t("tab_home")],
    ["all", `${t("tab_all")} (${games.length})`],
    ["installed", `${t("tab_installed")} (${games.filter((g) => g.installed).length})`],
    ["favorites", t("tab_favorites")],
    ["unplayed", t("tab_unplayed")],
  ];
  nav.innerHTML = tabs
    .map(
      ([id, label]) =>
        `<button type="button" data-section="${id}" class="${section === id ? "active" : ""}">${label}</button>`
    )
    .join("");
  if (!isHostWindows() && (settings.onlyPlayable || games.some(windowsOnlyGame))) {
    const only = document.createElement("button");
    only.type = "button";
    only.id = "only-playable-filter";
    only.className = settings.onlyPlayable ? "active" : "";
    only.setAttribute("aria-pressed", settings.onlyPlayable ? "true" : "false");
    only.title = "Hide games that cannot be played on this operating system";
    only.textContent = "Only playable";
    only.addEventListener("click", () => {
      playUiSound("move");
      setOnlyPlayable(!settings.onlyPlayable);
    });
    nav.appendChild(only);
  }
  nav.querySelectorAll("button[data-section]").forEach((btn) => {
    btn.addEventListener("click", () => {
      playUiSound("move");
      section = btn.dataset.section;
      focusRow = 0;
      focusIndex = 0;
      closeAllPanels();
      render();
    });
  });
}

function renderFilters() {
  const nav = document.getElementById("filters");
  const show = section !== "recent" || advanced;
  nav.hidden = !show || !!openPanel();
  if (nav.hidden) return;
  const counts = {};
  for (const g of games) counts[g.store] = (counts[g.store] || 0) + 1;
  const entries = [["all", `${t("all_stores")} (${games.length})`]];
  for (const [id, count] of Object.entries(counts)) {
    entries.push([id, `${STORE_LABELS[id] || id} (${count})`]);
  }
  nav.innerHTML = entries
    .map(
      ([id, label]) =>
        `<button type="button" data-filter="${escapeHtml(id)}" class="${filter === id ? "active" : ""}">${id === "all" ? "" : storeLogoSvg(id, true)}${escapeHtml(label)}</button>`
    )
    .join("");
  nav.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      playUiSound("move");
      filter = btn.dataset.filter;
      focusIndex = 0;
      render();
    });
  });
}

function renderHero(item) {
  const hero = document.getElementById("hero");
  const ambient = document.getElementById("ambient");
  if (!item || item.isStoreTile) {
    hero.hidden = true;
    return;
  }
  hero.hidden = false;
  const art = gameArt(item, "hero");
  const bg = document.getElementById("hero-bg");
  const artEl = document.getElementById("hero-art");
  if (art) {
    const cssUrl = `url("${art.replace(/"/g, '\\"')}")`;
    bg.style.backgroundImage = cssUrl;
    artEl.style.backgroundImage = cssUrl;
    artEl.style.opacity = "0.82";
    if (settings.backdrop) ambient.style.backgroundImage = cssUrl;
  } else {
    const tint = STORE_COLORS[item.store] || "#4f46e5";
    bg.style.backgroundImage = `linear-gradient(135deg, ${tint}, #0b1020)`;
    artEl.style.backgroundImage = "none";
    artEl.style.opacity = "0";
  }

  const chip = document.getElementById("hero-store");
  const storeName = STORE_LABELS[item.store] || item.store;
  const multi = item.dupStores && item.dupStores.length > 1 ? ` +${item.dupStores.length - 1}` : "";
  chip.innerHTML = `${storeLogoSvg(item.store, true)}${escapeHtml(storeName + multi)}`;
  chip.style.background = storeBadgeBackground(STORE_COLORS[item.store]);
  chip.title = item.dupStores && item.dupStores.length > 1 ? item.dupStores.map(storeLogoName).join(", ") : storeName;

  const statePill = document.getElementById("hero-state-pill");
  const dl = activeDownloads.get(item.id);
  if (dl && dl.status === "downloading") {
    statePill.hidden = false;
    statePill.textContent = `${t("btn_downloading")} ${Math.round(dl.percent || 0)}%`;
  } else {
    statePill.hidden = false;
    statePill.textContent = item.installed ? t("state_installed") : t("state_not_installed");
  }

  const pdbPill = document.getElementById("hero-protondb-pill");
  if (item.store === "steam" && item.store_id && protonDbCache.has(item.store_id)) {
    const r = protonDbCache.get(item.store_id);
    pdbPill.hidden = false;
    pdbPill.textContent = `ProtonDB: ${r.tier}`;
  } else {
    pdbPill.hidden = true;
  }

  document.getElementById("hero-title").textContent = item.title;
  const metaParts = [];
  if (item.developer) metaParts.push(item.developer);
  const pt = formatPlaytime(item.playtime_minutes);
  if (pt) metaParts.push(pt);
  const sz = formatBytes(item.install_size);
  if (sz) metaParts.push(sz);
  document.getElementById("hero-meta").textContent =
    metaParts.join("  •  ") || (item.installed ? t("state_ready_play") : t("state_ready_install"));

  const noteEl = document.getElementById("hero-note");
  if (item.note) {
    noteEl.textContent = item.note;
    noteEl.hidden = false;
  } else {
    noteEl.hidden = true;
  }

  const dlBar = document.getElementById("hero-dl-bar");
  const playBtn = document.getElementById("hero-play");
  if (dl && dl.status === "downloading") {
    dlBar.hidden = false;
    const pct = Math.min(100, Math.max(0, dl.percent || 0));
    document.getElementById("hero-dl-fill").style.width = `${pct}%`;
    const parts = [`${pct.toFixed(1)}%`];
    if (dl.speed) parts.push(dl.speed);
    if (dl.eta) parts.push(`ETA ${dl.eta}`);
    document.getElementById("hero-dl-text").textContent = parts.join(" • ");
    playBtn.textContent = t("btn_cancel_dl");
  } else {
    dlBar.hidden = true;
    playBtn.textContent = item.installed ? t("btn_play") : t("btn_install");
  }

  applyPlatformAction(playBtn, item);
  if (windowsOnlyGame(item)) {
    dlBar.hidden = true;
    statePill.textContent = windowsOnlyLabel(item);
    statePill.title = windowsOnlyDescription(item);
    noteEl.textContent = item.note || windowsOnlyDescription(item);
    noteEl.hidden = false;
    if (!metaParts.length) document.getElementById("hero-meta").textContent = windowsOnlyLabel(item);
  } else {
    statePill.removeAttribute("title");
  }

  const isFav = favorites.has(item.id) || item.favorite;
  document.getElementById("hero-fav").textContent = isFav ? t("btn_favorited") : t("btn_fav");
  document.getElementById("hero-settings").textContent = t("btn_game_settings");
}

function baseCardHtml(item, focused, rowIdx, idx) {
  const tint = STORE_COLORS[item.store] || "#4f46e5";
  if (item.isStoreTile) {
    return `
      <article class="card store-tile ${focused ? "focused" : ""}" data-row="${rowIdx}" data-idx="${idx}" style="--card-tint:${tint}">
        <div class="card-art">
          <span class="store-monogram">${storeLogoSvg(item.store, true)}</span>
        </div>
        <div class="card-body">
          <h4 class="title">${escapeHtml(item.title)}</h4>
          <div class="card-foot">
            <span class="card-meta">${escapeHtml(item.subtitle)}</span>
            <button type="button" class="play-button">${t("btn_open")}</button>
          </div>
        </div>
      </article>`;
  }
  const art = gameArt(item, "card");
  const dl = activeDownloads.get(item.id);
  const isDl = dl && dl.status === "downloading";
  const multiStore = !isDl && item.dupStores && item.dupStores.length > 1;
  const stateLabel = isDl
    ? `${Math.round(dl.percent || 0)}%`
    : item.dupStores && item.dupStores.length > 1
      ? `${item.dupStores.length} ${t("stores_word")}`
      : item.installed
        ? t("state_installed")
        : t("state_cloud");
  const stateClass = isDl ? "downloading" : item.installed ? "installed" : "";
  const meta = formatPlaytime(item.playtime_minutes) || (item.developer || "");
  const btnLabel = isDl ? t("btn_downloading") : item.installed ? t("btn_play") : t("btn_install");
  return `
    <article class="card ${focused ? "focused" : ""}" data-row="${rowIdx}" data-idx="${idx}" data-game-id="${escapeHtml(item.id || "")}" style="--card-tint:${tint}">
      <div class="card-art">
        ${
          art
            ? `<img src="${escapeHtml(art)}" alt="" loading="lazy">`
            : `<div class="card-fallback">${escapeHtml(item.title)}</div>`
        }
        <span class="store-badge icon-only" style="background:${storeBadgeBackground(tint)}" title="${escapeHtml(STORE_LABELS[item.store] || item.store)}">${storeLogoSvg(item.store)}</span>
        <span class="card-state ${stateClass}${multiStore ? " multi-store" : ""}"${multiStore ? ` title="${escapeHtml(item.dupStores.map(storeLogoName).join(", "))}"` : ""}>${multiStore ? item.dupStores.map((store) => storeLogoSvg(store, true)).join("") : ""}${escapeHtml(stateLabel)}</span>
        ${isDl ? `<div class="card-dl-strip"><span style="width:${Math.min(100, dl.percent || 0)}%"></span></div>` : ""}
      </div>
      <div class="card-body">
        <h4 class="title">${escapeHtml(item.title)}</h4>
        <div class="card-foot">
          <span class="card-meta">${escapeHtml(meta)}</span>
          <button type="button" class="play-button">${btnLabel}</button>
        </div>
      </div>
    </article>`;
}

function cardHtml(item, focused, rowIdx, idx) {
  const html = baseCardHtml(item, focused, rowIdx, idx);
  if (!windowsOnlyGame(item)) return html;
  const template = document.createElement("template");
  template.innerHTML = html.trim();
  const card = template.content.querySelector("article");
  card.classList.add("card-windows-only");
  card.title = windowsOnlyLabel(item) + ". " + windowsOnlyDescription(item);
  const state = card.querySelector(".card-state");
  if (state) {
    state.classList.remove("installed", "downloading", "multi-store");
    state.removeAttribute("title");
    state.textContent = windowsOnlyLabel(item);
  }
  const button = card.querySelector(".play-button");
  if (button) applyPlatformAction(button, item);
  return template.innerHTML;
}

function renderSidebarRecent() {
  const box = document.getElementById("guide-recent-list");
  if (!box) return;
  const sorted = [...games]
    .filter((g) => g.installed || recent.includes(g.id) || g.last_played)
    .sort((a, b) => {
      const la = a.last_played || (recent.indexOf(a.id) >= 0 ? 1e12 - recent.indexOf(a.id) : 0);
      const lb = b.last_played || (recent.indexOf(b.id) >= 0 ? 1e12 - recent.indexOf(b.id) : 0);
      return lb - la;
    })
    .slice(0, 6);
  const items = sorted.length ? sorted : games.slice(0, 6);
  box.innerHTML = items
    .map((g) => {
      const art = gameArt(g, "card");
      const storeLabel = STORE_LABELS[g.store] || g.store;
      return `
        <button type="button" class="guide-recent-item" data-recent-id="${escapeHtml(g.id)}" title="${escapeHtml(g.title)}">
          ${art ? `<img class="guide-recent-thumb" src="${escapeHtml(art)}" alt="" loading="lazy">` : `<span class="guide-recent-thumb"></span>`}
          <span class="guide-recent-meta">
            <strong>${escapeHtml(g.title)}</strong>
            <small>${escapeHtml(storeLabel)}</small>
          </span>
        </button>`;
    })
    .join("");
  box.querySelectorAll(".guide-recent-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.recentId;
      closeAllPanels();
      section = "all";
      filter = "all";
      searchText = "";
      const list = visibleGames();
      const idx = list.findIndex((g) => g.id === id);
      if (idx >= 0) focusIndex = idx;
      render();
    });
  });
}

function render() {
  renderSections();
  renderFilters();
  renderSidebarRecent();
  const grid = document.getElementById("grid");
  const empty = document.getElementById("empty");
  const main = document.querySelector("main");
  const panelOpen = !!openPanel();
  main.hidden = panelOpen;
  if (panelOpen) return;

  if (section === "recent") {
    const rows = homeRows();
    grid.classList.remove("grid-mode");
    if (!rows.length) {
      grid.innerHTML = "";
      empty.hidden = false;
      renderHero(null);
      return;
    }
    empty.hidden = true;
    focusRow = Math.max(0, Math.min(focusRow, rows.length - 1));
    focusIndex = Math.max(0, Math.min(focusIndex, rows[focusRow].items.length - 1));
    grid.innerHTML = rows
      .map(
        (row, rIdx) => `
      <div class="tile-row">
        <div class="row-head">
          <h3>${escapeHtml(row.title)}</h3>
          <span class="row-count">${row.items.length}</span>
        </div>
        <div class="row-strip">
          ${row.items.map((item, i) => cardHtml(item, rIdx === focusRow && i === focusIndex, rIdx, i)).join("")}
        </div>
      </div>`
      )
      .join("");
    renderHero(focusedItem());
  } else {
    const list = visibleGames();
    grid.classList.add("grid-mode");
    if (!list.length) {
      grid.innerHTML = "";
      empty.hidden = false;
      renderHero(null);
      return;
    }
    empty.hidden = true;
    focusRow = 0;
    focusIndex = Math.max(0, Math.min(focusIndex, list.length - 1));
    grid.innerHTML = list.map((item, i) => cardHtml(item, i === focusIndex, 0, i)).join("");
    renderHero(list[focusIndex]);
  }

  grid.querySelectorAll(".card").forEach((card) => {
    const r = Number(card.dataset.row);
    const i = Number(card.dataset.idx);
    card.addEventListener("click", (e) => {
      const clickedPlay = e.target.closest(".play-button");
      const alreadyFocused = focusRow === r && focusIndex === i;
      focusRow = r;
      focusIndex = i;
      render();
      if (clickedPlay || alreadyFocused) playFocused();
    });
  });

  const focusedEl = grid.querySelector(".card.focused");
  if (focusedEl) focusedEl.scrollIntoView({ block: "nearest", inline: "nearest" });
}

// ---- Actions: Play, Install, Cancel, Favorite -----------------------

function move(dx, dy) {
  if (section === "recent") {
    const rows = homeRows();
    if (!rows.length) return;
    if (dy !== 0) {
      focusRow = Math.max(0, Math.min(rows.length - 1, focusRow + dy));
      focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex));
    }
    if (dx !== 0) {
      focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex + dx));
    }
    render();
    return;
  }
  const list = visibleGames();
  if (!list.length) return;
  const grid = document.getElementById("grid");
  const cols = Math.max(1, getComputedStyle(grid).gridTemplateColumns.split(" ").length);
  focusIndex = Math.max(0, Math.min(list.length - 1, focusIndex + dx + dy * cols));
  render();
}

async function playFocused() {
  const item = focusedItem();
  if (!item) return;
  if (item.isStoreTile) {
    openStores(false);
    return;
  }
  if (windowsOnlyGame(item)) {
    await playWindowsOnlyGame(item);
    return;
  }
  const dl = activeDownloads.get(item.id);
  if (dl && dl.status === "downloading") {
    if (invoke) {
      try {
        toast(await invoke("cancel_download", { id: item.id }));
      } catch (e) {
        toast(`Could not cancel: ${e}`);
      }
    }
    return;
  }
  if (invoke) {
    try {
      const cmd = item.installed ? "launch_game" : "install_game";
      const message = await invoke(cmd, { id: item.id });
      toast(message);
    } catch (e) {
      if (String(e).includes("CLOUD_SAVE_CONFLICT:")) return;
      if (item.installed) toastLaunchFailure(`Could not launch ${item.title}: ${e}`, item.id);
      else toast(`Could not launch ${item.title}: ${e}`);
      return;
    }
  } else {
    toast(item.installed ? `Demo mode: launching ${item.title}…` : `Demo mode: installing ${item.title}…`);
  }
  if (item.installed) {
    const idx = recent.indexOf(item.id);
    if (idx >= 0) recent.splice(idx, 1);
    recent.unshift(item.id);
    localStorage.setItem("omniplay-recent", JSON.stringify(recent.slice(0, 40)));
    localPlay[item.id] = (localPlay[item.id] || 0) + 1;
    localStorage.setItem("omniplay-local-play", JSON.stringify(localPlay));
  }
}

function toggleFavorite() {
  const item = focusedItem();
  if (!item || item.isStoreTile) return;
  if (favorites.has(item.id)) favorites.delete(item.id);
  else favorites.add(item.id);
  localStorage.setItem("omniplay-favorites", JSON.stringify([...favorites]));
  render();
}

// ---- Panels ---------------------------------------------------------

const PANEL_IDS = ["stores", "downloads-panel", "tools-panel", "cloud-panel", "free-panel", "settings", "updates", "advanced", "game-settings", "game-detail"];

const OVERLAY_IDS = ["profiles-overlay", "launch-log-modal", "shot-lightbox", "quit-dialog", "switcher-overlay", "firstrun", "quick-panel", "feature-panel", "cloud-conflict-modal"];

function openPanel() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el && !el.hidden) return el;
  }
  return null;
}

function activeModalOrPanel() {
  for (const id of OVERLAY_IDS) {
    const el = document.getElementById(id);
    if (el && !el.hidden) return el;
  }
  return openPanel();
}

function focusFirstControl(container) {
  if (!container) return;
  requestAnimationFrame(() => {
    const first = [...container.querySelectorAll("button, input, select, textarea, summary, [tabindex='0']")].find(
      (el) => !el.hidden && !el.disabled && el.offsetParent !== null
    );
    if (first) first.focus();
  });
}

function closeAllPanels() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el) el.hidden = true;
  }
  document.getElementById("quick-panel").hidden = true;
  const lb = document.getElementById("shot-lightbox");
  if (lb) lb.hidden = true;
  const llm = document.getElementById("launch-log-modal");
  if (llm) llm.hidden = true;
  const sw = document.getElementById("switcher-overlay");
  if (sw) sw.hidden = true;
  document.getElementById("feature-panel").hidden = true;
  updateRailActive("guide-home");
}

function showOnlyPanel(panelId, railId) {
  closeAllPanels();
  const panel = document.getElementById(panelId);
  panel.hidden = false;
  if (railId) updateRailActive(railId);
  render();
  window.scrollTo({ top: 0, behavior: "instant" });
  focusFirstControl(panel);
}

function updateRailActive(activeId) {
  document.querySelectorAll("#guide button").forEach((b) => {
    b.classList.toggle("active", b.id === activeId);
  });
}

function back() {
  const profilesOverlay = document.getElementById("profiles-overlay");
  if (profilesOverlay && !profilesOverlay.hidden) {
    window.OmniPlayProfiles?.back();
    return;
  }
  const llm = document.getElementById("launch-log-modal");
  if (llm && !llm.hidden) {
    closeLaunchLog();
    return;
  }
  const lb = document.getElementById("shot-lightbox");
  if (lb && !lb.hidden) {
    closeShotLightbox();
    return;
  }
  const sw = document.getElementById("switcher-overlay");
  if (sw && !sw.hidden) {
    sw.hidden = true;
    return;
  }
  if (!document.getElementById("quit-dialog").hidden) {
    closeQuitDialog();
    return;
  }
  if (!document.getElementById("firstrun").hidden) {
    dismissFirstRun();
    return;
  }
  if (!document.getElementById("quick-panel").hidden) {
    document.getElementById("quick-panel").hidden = true;
    return;
  }
  if (openPanel()) {
    closeAllPanels();
    render();
    return;
  }
  if (searchText) {
    searchText = "";
    document.getElementById("search").value = "";
    render();
    return;
  }
  requestQuit();
}

// ---- Stores & Accounts (in-app sign-in!) ----------------------------

function openStores(focusManual = false) {
  showOnlyPanel("stores", focusManual ? "guide-add" : "guide-stores");
  renderStores();
  if (focusManual) {
    document.getElementById("manual-title").focus();
  }
}

function renderStores() {
  const list = document.getElementById("stores-list");
  const items = (storeStatuses.length ? storeStatuses : DEMO_STORES).map((s) =>
    !isHostWindows() && s.id === "xbox"
      ? {
          ...s,
          label: "Microsoft Store / Xbox",
          state: "unsupported",
          action: "none",
          supports_api_key: false,
          error: null,
          detail: document.getElementById("stores-msstore-notice")?.dataset.summary || s.detail,
        }
      : s
  );
  applyPlatformNotices();
  list.innerHTML = items
    .map((s) => {
      const color = STORE_COLORS[s.id] || "#4f46e5";
      const logo = storeLogoSvg(s.id, true);
      const pillClass = s.state === "connected" ? "ok" : s.state === "ready" || s.state === "backend-missing" ? "ready" : "";
      const pillText =
        s.state === "connected"
          ? s.username
            ? `${t("store_connected")} · ${s.username}`
            : t("store_connected")
          : s.state === "backend-missing"
            ? t("store_oneclick")
            : s.state === "ready"
              ? t("store_ready_signin")
              : s.state === "detect-only"
                ? t("store_local")
                : s.state === "manual"
                  ? "Manual"
                  : s.state === "unsupported" ? "Windows only" : t("store_not_detected");

      let primaryBtn = "";
      if (s.action === "connect") {
        const label = s.state === "backend-missing" ? t("store_install_connect") : t("store_connect");
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="${s.state === "backend-missing" ? "install-backend" : "connect"}">${label}</button>`;
      } else if (s.action === "disconnect") {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="disconnect">${t("store_disconnect")}</button>`;
      } else if (s.action === "none" && s.state === "unsupported") {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="cloud">Open Xbox Cloud Gaming</button>`;
      } else if (s.action === "add-manual") {
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="add-manual">${t("btn_add_game")}</button>`;
      } else {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="rescan">${t("btn_rescan_short")}</button>`;
      }

      const apiKeySection = s.supports_api_key
        ? `<details>
            <summary>${s.has_api_key ? "API key saved — edit" : "Sync owned games (API key)"}</summary>
            <p>${
              s.id === "steam"
                ? "Optional: paste your Steam Web API key (steamcommunity.com/dev/apikey) to also list games you own but haven't installed."
                : "Optional: paste your itch.io API key (itch.io/user/settings/api-keys) to sync your owned library."
            }</p>
            <div class="inline-code-form">
              <input type="password" class="api-key-input" data-store="${s.id}" placeholder="Paste API key…">
              ${s.id === "steam" ? `<input type="text" class="steam-id-input" placeholder="SteamID64 (auto-detected if blank)">` : ""}
              <button type="button" class="btn-primary api-key-save" data-store="${s.id}">Save</button>
            </div>
          </details>`
        : "";

      const fallbackCode =
        (s.id === "gog" || s.id === "epic") && !s.signed_in
          ? `<details>
              <summary>Details &amp; manual code fallback</summary>
              <p>${escapeHtml(s.detail)}</p>
              <div class="inline-code-form">
                <input type="text" class="code-input" data-store="${s.id}" placeholder="Paste authorization code…">
                <button type="button" class="btn-ghost code-submit" data-store="${s.id}">Sign in with code</button>
              </div>
            </details>`
          : !s.supports_api_key
            ? `<details><summary>Details</summary><p>${escapeHtml(s.detail)}</p></details>`
            : "";

      return `
        <article class="store-card ${s.state === "connected" ? "connected" : ""}" data-store-card="${s.id}">
          <div class="store-card-head">
            <div class="store-logo" style="background:${storeBadgeBackground(color)}">${logo}</div>
            <div class="store-card-meta">
              <h3>${escapeHtml(s.label)} <span class="store-pill ${pillClass}">${escapeHtml(pillText)}</span></h3>
              <p class="store-count" data-count>${s.games} game${s.games === 1 ? "" : "s"} in library</p>
            </div>
          </div>
          <progress class="store-progress" data-store-progress="${s.id}" max="100" value="0" hidden></progress>
          ${s.error ? `<p class="store-error">${escapeHtml(s.error)}</p>` : ""}
          <div class="store-actions">${primaryBtn}</div>
          ${apiKeySection}
          ${fallbackCode}
        </article>`;
    })
    .join("");

  list.querySelectorAll('[data-store-card="xbox"] .store-count').forEach((el) => {
    if (!isHostWindows()) el.textContent = "Microsoft Store is Windows-only.";
    el.removeAttribute("data-count");
  });
  list.querySelectorAll("[data-count]").forEach((el) => el.removeAttribute("data-count"));

  list.querySelectorAll(".store-primary").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.store;
      const action = btn.dataset.action;
      const store = items.find((x) => x.id === id);
      if (action === "cloud") {
      closeAllPanels();
      openCloudPanel();
    } else if (action === "install-backend") installAndConnect(store, btn);
      else if (action === "connect") connectStore(store, btn);
      else if (action === "disconnect") disconnectStore(store);
      else if (action === "add-manual") document.getElementById("manual-title").focus();
      else rescanStores(true);
    });
  });

  list.querySelectorAll(".code-submit").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const store = btn.dataset.store;
      const input = btn.parentElement.querySelector(".code-input");
      if (!invoke) {
        toast("Demo mode: sign-in works in the installed app.");
        return;
      }
      try {
        toast(await invoke("store_connect_code", { store, code: input.value }));
        input.value = "";
        await loadLibrary(true);
      } catch (e) {
        toast(`Sign-in failed: ${e}`);
      }
    });
  });

  list.querySelectorAll(".api-key-save").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const store = btn.dataset.store;
      const key = btn.parentElement.querySelector(".api-key-input")?.value || "";
      const steamId = btn.parentElement.querySelector(".steam-id-input")?.value || null;
      if (!invoke) {
        toast("Demo mode: API keys are saved in the installed app.");
        return;
      }
      try {
        toast(await invoke("save_store_key", { store, key, steamId }));
        await loadLibrary(true);
      } catch (e) {
        toast(`Could not save key: ${e}`);
      }
    });
  });
}

async function rescanStores(refresh = true) {
  const status = document.getElementById("stores-status");
  status.hidden = false;
  status.textContent = "Scanning all connected stores…";
  await loadLibrary(refresh);
  status.textContent = `Found ${games.length} game${games.length === 1 ? "" : "s"}.`;
}

async function installAndConnect(store, button) {
  if (!invoke) {
    toast(`Demo mode: ${store.label} installs its engine and signs in inside the app.`);
    return;
  }
  button.disabled = true;
  button.textContent = "Installing engine…";
  try {
    toast(await invoke("install_backend", { store: store.id }));
    button.textContent = "Opening sign-in…";
    toast(await invoke("store_connect", { store: store.id }));
  } catch (e) {
    toast(`Could not connect ${store.label}: ${e}`);
  } finally {
    button.disabled = false;
    renderStores();
  }
}

async function connectStore(store, button) {
  if (!invoke) {
    toast(`Demo mode: ${store.label} opens an in-app sign-in window.`);
    return;
  }
  if (button) {
    button.disabled = true;
    button.textContent = "Opening sign-in…";
  }
  try {
    toast(await invoke("store_connect", { store: store.id }));
  } catch (e) {
    toast(`Could not open ${store.label} sign-in: ${e}`);
  } finally {
    if (button) button.disabled = false;
    renderStores();
  }
}

async function disconnectStore(store) {
  if (!invoke) {
    toast(`Demo mode: disconnected ${store.label}.`);
    return;
  }
  try {
    toast(await invoke("store_disconnect", { store: store.id }));
    await loadLibrary(true);
  } catch (e) {
    toast(`Could not disconnect ${store.label}: ${e}`);
  }
}

// ---- Live Downloads panel -------------------------------------------

function openDownloads() {
  showOnlyPanel("downloads-panel", "guide-downloads");
  renderDownloads();
}

function updateDownloadIndicators() {
  const active = [...activeDownloads.values()].filter((d) => d.status === "downloading");
  const pill = document.getElementById("downloads-pill");
  const badge = document.getElementById("guide-dl-badge");
  if (active.length) {
    pill.hidden = false;
    badge.hidden = false;
    badge.textContent = String(active.length);
    const first = active[0];
    const pct = Math.round(first.percent || 0);
    document.getElementById("downloads-pill-text").textContent =
      active.length === 1 ? `${first.title} · ${pct}%` : `${active.length} downloads · ${pct}%`;
  } else {
    pill.hidden = true;
    badge.hidden = true;
  }
  if (!document.getElementById("downloads-panel").hidden) renderDownloads();
  renderHero(focusedItem());
}

function renderDownloads() {
  const box = document.getElementById("downloads-list");
  const items = [...activeDownloads.values()];
  if (!items.length) {
    box.innerHTML = `<p class="setting-hint">No downloads yet. Pick any un-installed Epic, GOG, or Amazon game and press Install.</p>`;
    return;
  }
  box.innerHTML = items
    .map((d) => {
      const pct = Math.min(100, Math.max(0, d.percent || 0));
      const info =
        d.status === "downloading"
          ? [`${pct.toFixed(1)}%`, d.speed, d.eta ? `ETA ${d.eta}` : ""].filter(Boolean).join(" • ")
          : d.message || d.status;
      return `
        <div class="dl-item">
          <div class="dl-item-head">
            <div>
              <div class="dl-item-title">${escapeHtml(d.title)}</div>
              <div class="dl-item-sub">${escapeHtml(STORE_LABELS[d.store] || d.store)} · ${escapeHtml(info)}</div>
            </div>
            ${
              d.status === "downloading"
                ? `<button type="button" class="btn-danger dl-cancel" data-id="${escapeHtml(d.id)}">Cancel</button>`
                : ""
            }
          </div>
          ${d.status === "downloading" ? `<div class="dl-track"><div class="dl-fill" style="width:${pct}%"></div></div>` : ""}
        </div>`;
    })
    .join("");
  box.querySelectorAll(".dl-cancel").forEach((btn) => {
    btn.addEventListener("click", async () => {
      if (!invoke) return;
      try {
        toast(await invoke("cancel_download", { id: btn.dataset.id }));
      } catch (e) {
        toast(String(e));
      }
    });
  });
}

// ---- Game settings modal --------------------------------------------

let currentSettingsGame = null;

async function openGameSettings() {
  const item = focusedItem();
  if (!item || item.isStoreTile) return;
  currentSettingsGame = item;
  showOnlyPanel("game-settings", null);
  const restrictedSettings = windowsOnlyGame(item);
  for (const id of ["settings-proton", "settings-prefix"]) {
    const row = document.getElementById(id)?.closest(".setting-row");
    if (row) row.hidden = restrictedSettings;
  }
  document.getElementById("settings-title").textContent = item.title;
  document.getElementById("settings-subtitle").textContent =
    `${STORE_LABELS[item.store] || item.store} · ${item.installed ? "Installed" : "Not installed"}`;

  if (restrictedSettings) {
    document.getElementById("settings-subtitle").textContent =
      (STORE_LABELS[item.store] || item.store) + " · " + windowsOnlyDescription(item);
  }

  // Populate Proton dropdown
  const pSel = document.getElementById("settings-proton");
  pSel.innerHTML = `<option value="">Default (GE-Proton preferred)</option>` +
    runnerOptionsHtml(detectedProtons.map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`).join(""));

  // Load persisted Rust options + local upscale preferences
  let rustOpts = {
    proton: "", args: "", env: "", gamemode: false, mangohud: false,
    gamescope: false, gamescope_resolution: "", offline: false,
    perf_profile: null, fps_cap: null, upscaler: null,
    render_resolution: "", upscale_quality: null, custom_prefix: "",
  };
  if (invoke) {
    try {
      rustOpts = await invoke("get_game_options", { id: item.id });
    } catch { /* ignore */ }
  }
  const local = gameSettings[item.id] || {};
  pSel.value = rustOpts.proton || local.proton || "";
  document.getElementById("settings-options").value = rustOpts.args || local.options || "";
  document.getElementById("settings-env").value = rustOpts.env || "";
  document.getElementById("settings-prefix").value = rustOpts.custom_prefix || local.prefix || "";
  document.getElementById("settings-perf-profile").value = rustOpts.perf_profile || local.perfProfile || "";
  if (window.OmniPlayHandheldHw) {
    window.OmniPlayHandheldHw.syncGameTdpInput(rustOpts.tdp_watts ?? local.tdpWatts ?? null);
  }
  document.getElementById("settings-fps-cap").value = rustOpts.fps_cap ? String(rustOpts.fps_cap) : (local.fpsCap ? String(local.fpsCap) : "");
  document.getElementById("settings-gamemode").checked = !!rustOpts.gamemode;
  document.getElementById("settings-mangohud").checked = !!rustOpts.mangohud;
  document.getElementById("settings-gamescope").checked = !!rustOpts.gamescope;
  document.getElementById("settings-offline").checked = !!rustOpts.offline;
  document.getElementById("settings-upscaler").value = rustOpts.upscaler || local.upscaler || "none";
  document.getElementById("settings-quality").value = String(rustOpts.upscale_quality ?? local.quality ?? 2);
  document.getElementById("settings-render").value = rustOpts.render_resolution || local.render || "";
  refreshGameShaderCache(item.id);
  document.getElementById("settings-output").value = rustOpts.gamescope_resolution || local.output || "";
  document.getElementById("settings-optiscaler-ack").checked = !!local.optiscalerAck;
  updateOptiscalerWarning();

  // Per-game controller remapping profile
  const savedCtrl = rustOpts.controller_profile || local.controllerProfile || null;
  perGameCtrlState.gameId = item.id;
  perGameCtrlState.profile = savedCtrl
    ? normalizeControllerProfile(savedCtrl, item.id)
    : globalDefaultControllerProfile
      ? normalizeControllerProfile({ ...globalDefaultControllerProfile, game_id: item.id }, item.id)
      : createDefaultControllerProfile(item.id);
  const ctrlModeSel = document.getElementById("settings-ctrl-mode");
  if (ctrlModeSel) {
    ctrlModeSel.value = savedCtrl ? "custom" : "inherit";
  }
  renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
    onChange: updatePerGameCtrlSummary,
    gameId: item.id,
  });
  updatePerGameCtrlSummary();

  const ptEl = document.getElementById("settings-playtime");
  const ptText = formatPlaytime(item.playtime_minutes);
  const launches = localPlay[item.id] || 0;
  ptEl.textContent = ptText
    ? `Playtime: ${ptText}${launches ? ` (${launches} launch${launches === 1 ? "" : "es"} from OmniPlay)` : ""}`
    : launches
      ? `Launched ${launches} time${launches === 1 ? "" : "s"} from OmniPlay`
      : "No playtime recorded yet.";

  const pdbEl = document.getElementById("settings-protondb");
  if (item.store === "steam" && item.store_id && invoke) {
    pdbEl.textContent = "Checking ProtonDB…";
    try {
      const rating = await invoke("fetch_protondb", { appid: Number(item.store_id) });
      protonDbCache.set(item.store_id, rating);
      pdbEl.textContent = `ProtonDB rating: ${rating.tier.toUpperCase()} (${rating.total_reports} reports)`;
    } catch {
      pdbEl.textContent = "ProtonDB rating unavailable.";
    }
  } else {
    pdbEl.textContent = "";
  }

  const uninstallBtn = document.getElementById("settings-uninstall");
  uninstallBtn.hidden = !(
    item.installed &&
    ["steam", "epic", "gog", "amazon", "manual"].includes(item.store)
  );
}

function updateOptiscalerWarning() {
  const show = document.getElementById("settings-upscaler").value === "optiscaler";
  document.getElementById("settings-upscale-warning").hidden = !show;
}

// ---- Advanced catalog -----------------------------------------------

function renderAdvanced() {
  const list = document.getElementById("advanced-list");
  list.innerHTML = ADVANCED_FEATURES.map(
    ([group, items]) => `
    <div class="adv-group">
      <h3>${escapeHtml(group)}</h3>
      <div class="adv-cards">
        ${items
          .map(
            ([label, mod, state, detail, action]) => `
          <button type="button" class="adv-card ${state}" data-label="${escapeHtml(label)}" data-state="${state}" data-detail="${escapeHtml(detail)}" data-action="${action || ""}">
            <strong>${escapeHtml(label)}</strong>
            <span>${state === "working" ? "Ready" : "Core logic"} · ${escapeHtml(mod)}</span>
          </button>`
          )
          .join("")}
      </div>
    </div>`
  ).join("");
  list.querySelectorAll(".adv-card").forEach((btn) => {
    btn.addEventListener("click", () =>
      openFeature(btn.dataset.label, btn.dataset.state, btn.dataset.detail, btn.dataset.action)
    );
  });
}

function openFeature(label, state, detail, action) {
  const panel = document.getElementById("feature-panel");
  panel.hidden = false;
  document.getElementById("feature-title").textContent = label;
  document.getElementById("feature-status").textContent =
    state === "working" ? "Status: Ready to use" : "Status: Core logic implemented";
  document.getElementById("feature-detail").textContent = detail;
  const actBtn = document.getElementById("feature-action");
  if (action) {
    actBtn.hidden = false;
    actBtn.textContent =
      action === "stores"
        ? "Open Stores"
        : action === "downloads"
          ? "Open Downloads"
          : action === "quick"
            ? "Open Gaming Mode"
            : action === "tools"
              ? "Open Console Hub"
              : action === "updates"
                ? "Open Updates"
                : action === "game-settings"
                  ? "Open Game Settings"
                  : "Open Settings";
    actBtn.onclick = () => {
      if (action === "stores") openStores(false);
      else if (action === "downloads") openDownloads();
      else if (action === "quick") openQuickPanel();
      else if (action === "tools") openToolsPanel("emulators");
      else if (action === "updates") showOnlyPanel("updates", "guide-updates");
      else if (action === "game-settings") openGameSettings();
      else openSettings();
    };
  } else {
    actBtn.hidden = true;
  }
  panel.scrollIntoView({ block: "nearest" });
}

// ---- Settings screen ------------------------------------------------

function applySettings() {
  document.body.dataset.theme = settings.theme;
  document.body.dataset.tiles = settings.tileSize;
  document.body.classList.toggle("big-picture", !!settings.bigPicture);
  document.body.classList.toggle("no-backdrop", !settings.backdrop);
  document.body.classList.toggle("no-anim", !settings.animations);
  document.getElementById("clock").hidden = !settings.showClock;
  applyI18n();
  if (typeof syncBigPictureButton === "function") syncBigPictureButton();
}

function applyTextScale() {
  const scales = [1, 1.25, 1.5];
  const scale = scales[textScaleIndex] || 1;
  document.documentElement.style.setProperty("--text-scale", String(scale));
  localStorage.setItem("omniplay-text-scale", String(textScaleIndex));
  window.OmniPlayAccessibility?.apply();
}

function openSettings() {
  showOnlyPanel("settings", "guide-settings");
  refreshSettingsDynamic();
}

function renderScanFolders() {
  const ul = document.getElementById("set-scan-folders");
  ul.innerHTML = settings.scanFolders
    .map(
      (f, idx) =>
        `<li><span>${escapeHtml(f)}</span><button type="button" class="btn-ghost" data-rm-folder="${idx}">Remove</button></li>`
    )
    .join("");
  ul.querySelectorAll("[data-rm-folder]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      settings.scanFolders.splice(Number(btn.dataset.rmFolder), 1);
      saveSettings();
      await syncRustConfig();
      renderScanFolders();
      loadLibrary(false);
    });
  });
}

function readSteamCloseDelay() {
  const raw = document.getElementById("set-steam-bg-close-delay")?.dataset.seconds;
  if (raw === undefined || raw === "") return 30;
  const value = Number(raw);
  return Number.isFinite(value) ? Math.min(3600, Math.max(0, Math.round(value))) : 30;
}

function showSteamCloseDelay(seconds) {
  const el = document.getElementById("set-steam-bg-close-delay");
  if (!el) return;
  el.dataset.seconds = String(seconds);
  el.textContent = "Delay before closing Steam: " + seconds + " seconds";
}

document.getElementById("set-steam-bg-close-delay")?.addEventListener("click", async () => {
  const choices = [5, 15, 30, 60, 120, 300];
  const current = readSteamCloseDelay();
  showSteamCloseDelay(choices.find((v) => v > current) ?? choices[0]);
  await syncRustConfig();
});

function readSteamBgForm() {
  const pathVal = document.getElementById("set-steamcmd-path")?.value.trim() || "";
  const userVal = document.getElementById("set-steamcmd-user")?.value.trim() || "";
  return {
    enabled: !!document.getElementById("set-steam-bg-enabled")?.checked,
    start_on_launch: !!document.getElementById("set-steam-bg-startup")?.checked,
    shutdown_after_session: !!document.getElementById("set-steam-bg-shutdown")?.checked,
    close_after_game: !!document.getElementById("set-steam-bg-close-game")?.checked,
    close_after_game_delay_secs: readSteamCloseDelay(),
    use_steamcmd: !!document.getElementById("set-steamcmd-enabled")?.checked,
    steamcmd_path: pathVal || null,
    steamcmd_username: userVal || null,
  };
}

function applySteamStatusUi(st) {
  const badge = document.getElementById("set-steam-badge");
  const msgEl = document.getElementById("set-steam-status");
  const startBtn = document.getElementById("set-steam-start");
  const stopBtn = document.getElementById("set-steam-stop");
  const cmdEl = document.getElementById("set-steamcmd-status");
  const cmdToggle = document.getElementById("set-steamcmd-enabled");
  const cmdLogin = document.getElementById("set-steamcmd-login");
  if (!badge || !msgEl) return;

  const labels = {
    not_installed: ["Not installed", ""],
    stopped: ["Stopped", ""],
    starting: ["Starting…", "ready"],
    running_hidden: ["Running hidden", "ok"],
    running: ["Running", "ok"],
    stopping: ["Stopping…", "ready"],
  };
  const [label, cls] = labels[st?.state] || ["Unknown", ""];
  badge.textContent = label;
  badge.className = "store-pill" + (cls ? " " + cls : "");
  msgEl.textContent = st?.message || "";
  if (startBtn) {
    startBtn.disabled = !st?.installed || st.state === "running_hidden" || st.state === "running" || st.state === "starting";
  }
  if (stopBtn) {
    stopBtn.disabled = !st?.installed || (st.state !== "running_hidden" && st.state !== "running");
  }
  if (cmdEl) {
    cmdEl.textContent = st?.steamcmd_available
      ? `Detected: ${st.steamcmd_path}`
      : "Not detected. Install SteamCMD (or set a custom path below) to enable CLI downloads.";
  }
  if (cmdToggle && !st?.steamcmd_available && !document.getElementById("set-steamcmd-path")?.value.trim()) {
    cmdToggle.title = "Install SteamCMD or set a custom path to use CLI downloads.";
  }
  if (cmdLogin) {
    cmdLogin.disabled = !st?.steamcmd_available;
  }
}

async function refreshSteamStatus() {
  if (!invoke) {
    applySteamStatusUi({
      state: "stopped",
      installed: true,
      steamcmd_available: false,
      message: "Demo mode: Invisible Steam manages the local Steam client in the installed app.",
    });
    return;
  }
  try {
    const st = await invoke("steam_status");
    applySteamStatusUi(st);
  } catch (e) {
    const msgEl = document.getElementById("set-steam-status");
    if (msgEl) msgEl.textContent = String(e);
  }
}

async function syncRustConfig() {
  if (!invoke || !rustConfig) return;
  rustConfig.install_dir = settings.downloadDir || null;
  rustConfig.default_proton = settings.protonDefault || null;
  rustConfig.extra_folders = [...settings.scanFolders];
  rustConfig.steam_background = readSteamBgForm();
  try {
    rustConfig = await invoke("save_config", { config: rustConfig });
  } catch (e) {
    toast(`Could not save config: ${e}`);
  }
}

async function refreshSettingsDynamic() {
  const versionEl = document.getElementById("about-version");
  if (invoke) {
    try {
      versionEl.textContent = `v${await invoke("app_version")}`;
    } catch { /* demo */ }
    try {
      rustConfig = await invoke("get_config");
      if (rustConfig.install_dir) {
        settings.downloadDir = rustConfig.install_dir;
        document.getElementById("set-download-dir").value = rustConfig.install_dir;
      }
      if (rustConfig.default_proton) {
        settings.protonDefault = rustConfig.default_proton;
      }
      if (Array.isArray(rustConfig.extra_folders) && rustConfig.extra_folders.length) {
        for (const f of rustConfig.extra_folders) {
          if (!settings.scanFolders.includes(f)) settings.scanFolders.push(f);
        }
        renderScanFolders();
      }
      const sb = rustConfig.steam_background || {};
      const elEnabled = document.getElementById("set-steam-bg-enabled");
      const elStartup = document.getElementById("set-steam-bg-startup");
      const elShutdown = document.getElementById("set-steam-bg-shutdown");
      const elCmdEnabled = document.getElementById("set-steamcmd-enabled");
      const elCmdPath = document.getElementById("set-steamcmd-path");
      const elCmdUser = document.getElementById("set-steamcmd-user");
      if (elEnabled) elEnabled.checked = sb.enabled !== false;
      if (elStartup) elStartup.checked = !!sb.start_on_launch;
      if (elShutdown) elShutdown.checked = !!sb.shutdown_after_session;
      const elCloseGame = document.getElementById("set-steam-bg-close-game");
      const elCloseDelay = document.getElementById("set-steam-bg-close-delay");
      if (elCloseGame) elCloseGame.checked = sb.close_after_game !== false;
      if (elCloseDelay) {
        showSteamCloseDelay(Number.isFinite(sb.close_after_game_delay_secs) ? sb.close_after_game_delay_secs : 30);
      }
      if (elCmdEnabled) elCmdEnabled.checked = !!sb.use_steamcmd;
      if (elCmdPath) elCmdPath.value = sb.steamcmd_path || "";
      if (elCmdUser) elCmdUser.value = sb.steamcmd_username || "";
      if (rustConfig.default_controller_profile) {
        globalDefaultControllerProfile = normalizeControllerProfile(
          rustConfig.default_controller_profile,
          "default"
        );
        globalCtrlState.profile = normalizeControllerProfile(
          rustConfig.default_controller_profile,
          "default"
        );
      }
    } catch { /* demo */ }
    try {
      const presets = await invoke("controller_presets");
      if (Array.isArray(presets) && presets.length) controllerPresets = presets;
    } catch { /* keep fallback presets */ }
    try {
      const defProf = await invoke("get_default_controller_profile");
      globalDefaultControllerProfile = defProf
        ? normalizeControllerProfile(defProf, "default")
        : null;
      globalCtrlState.profile = globalDefaultControllerProfile
        ? normalizeControllerProfile(globalDefaultControllerProfile, "default")
        : createDefaultControllerProfile("default");
    } catch { /* demo */ }
    await refreshSteamStatus();
    await refreshRetroAchievementsSettings();
    try {
      detectedProtons = await invoke("proton_builds");
      const sel = document.getElementById("set-proton-default");
      sel.innerHTML =
        `<option value="">Automatic (GE-Proton preferred)</option>` +
        runnerOptionsHtml(detectedProtons
          .map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`)
          .join(""));
      sel.value = settings.protonDefault || "";
      refreshRunnerManager();
      document.getElementById("set-proton-status").textContent = detectedProtons.length
        ? `${detectedProtons.length} Proton build${detectedProtons.length === 1 ? "" : "s"} detected.`
        : "No Proton builds detected yet. Click Install latest GE-Proton below.";
    } catch { /* demo */ }
  }
  renderGlobalControllerEditor();
}

// ---- Window controls & Quit -----------------------------------------

async function windowCommand(command) {
  if (!invoke) return null;
  try {
    return await invoke(command);
  } catch (e) {
    toast(String(e));
    return null;
  }
}

function requestQuit() {
  if (downloadsInProgress() || settings.confirmQuit) {
    openQuitDialog();
  } else {
    quitNow();
  }
}

function openQuitDialog() {
  const msg = document.getElementById("quit-message");
  msg.textContent = downloadsInProgress() ? t("quit_msg_dl") : t("quit_msg_saved");
  document.getElementById("quit-dialog").hidden = false;
  document.getElementById("quit-cancel").focus();
}

function closeQuitDialog() {
  document.getElementById("quit-dialog").hidden = true;
}

async function quitNow() {
  closeQuitDialog();
  if (invoke) await windowCommand("window_close");
  else toast("Demo mode: quitting works in the installed app.");
}

async function toggleFullscreen() {
  await windowCommand("window_toggle_fullscreen");
}

// ---- Updates & Autostart --------------------------------------------

const updateChannel = document.getElementById("update-channel");
const updateAuto = document.getElementById("update-auto");
const autostartToggle = document.getElementById("autostart-toggle");

updateChannel.value = localStorage.getItem("omniplay-update-channel") || "stable";
updateAuto.checked = localStorage.getItem("omniplay-update-auto") !== "0";

function showUpdateBanner(text) {
  document.getElementById("update-banner-text").textContent = text;
  document.getElementById("update-banner").hidden = false;
}

async function checkForUpdates(announce) {
  const statusEl = document.getElementById("update-status");
  const setStatus = document.getElementById("set-update-status");
  const installBtn = document.getElementById("update-install");
  const setInstallBtn = document.getElementById("set-update-install");
  if (!invoke) {
    if (announce) toast("Demo mode: updates run in the installed app.");
    return;
  }
  try {
    const version = await invoke("app_version");
    document.getElementById("update-current").textContent = `Current version: v${version}`;
    const decision = await invoke("check_update", { channel: updateChannel.value });
    const kind = decision.status || decision.kind;
    if (kind === "update_available" || kind === "update-available") {
      const text = `OmniPlay v${decision.version} is available!`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = false;
      if (setInstallBtn) setInstallBtn.hidden = false;
      showUpdateBanner(text);
      if (announce) toast(text);
    } else if (kind === "up_to_date" || kind === "up-to-date") {
      const text = `OmniPlay v${version} is up to date.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = true;
      if (setInstallBtn) setInstallBtn.hidden = true;
      if (announce) toast(text);
    } else {
      const text = `New release v${decision.version || ""} available on GitHub Releases.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = true;
      if (setInstallBtn) setInstallBtn.hidden = true;
      if (announce) toast(text);
    }
  } catch (e) {
    if (announce) toast(`Update check failed: ${e}`, true);
  }
}

async function refreshAutostart() {
  if (!invoke) return;
  try {
    const enabled = await invoke("autostart_status");
    autostartToggle.checked = enabled;
    document.getElementById("set-autostart").checked = enabled;
  } catch { /* ignore */ }
}

// ---- Panel gamepad navigation ---------------------------------------

function panelControls() {
  const panel = activeModalOrPanel();
  if (!panel) return [];
  return [...panel.querySelectorAll("button, input, select, textarea, summary, [tabindex='0']")].filter(
    (el) => !el.hidden && !el.disabled && el.offsetParent !== null
  );
}

function movePanelFocus(key) {
  const controls = panelControls();
  if (!controls.length) return;
  const i = controls.indexOf(document.activeElement);
  const delta = key === "ArrowDown" || key === "ArrowRight" ? 1 : -1;
  const next = i < 0 ? 0 : (i + delta + controls.length) % controls.length;
  controls[next].focus();
}

// ---- Wire up DOM events ---------------------------------------------

let currentDetailGame = null;
let autoArtTriggered = false;

async function openGameDetail(item = focusedItem()) {
  if (!item || item.isStoreTile) return;
  currentDetailGame = item;
  showOnlyPanel("game-detail", null);

  const heroArt = gameArt(item, "hero");
  const coverArt = safeArtUrl(item.cover || item.banner || item.hero || "");
  const backdrop = document.getElementById("gd-backdrop");
  backdrop.style.backgroundImage = heroArt
    ? `url("${heroArt.replace(/"/g, '\\"')}")`
    : `linear-gradient(135deg, ${STORE_COLORS[item.store] || "#107c10"}, #15181c)`;

  const poster = document.getElementById("gd-poster");
  const fallback = document.getElementById("gd-poster-fallback");
  if (coverArt) {
    poster.src = coverArt;
    poster.hidden = false;
    fallback.hidden = true;
  } else {
    poster.hidden = true;
    fallback.textContent = item.title;
    fallback.hidden = false;
  }

  const storeChip = document.getElementById("gd-store");
  const storeName = STORE_LABELS[item.store] || item.store;
  storeChip.innerHTML = `${storeLogoSvg(item.store, true)}${escapeHtml(storeName)}`;
  storeChip.style.background = storeBadgeBackground(STORE_COLORS[item.store]);
  storeChip.title = item.dupStores && item.dupStores.length > 1 ? item.dupStores.map(storeLogoName).join(", ") : storeName;

  document.getElementById("gd-state").textContent = item.installed
    ? t("state_installed")
    : t("state_not_installed");
  document.getElementById("gd-title").textContent = item.title;
  document.getElementById("gd-dev").textContent =
    item.developer || (item.installed ? t("state_ready_play") : t("state_ready_install"));

  const noteEl = document.getElementById("gd-note");
  if (item.note) {
    noteEl.textContent = item.note;
    noteEl.hidden = false;
  } else {
    noteEl.hidden = true;
  }

  const dl = activeDownloads.get(item.id);
  const dlBar = document.getElementById("gd-dl-bar");
  const playBtn = document.getElementById("gd-play");
  if (dl && dl.status === "downloading") {
    dlBar.hidden = false;
    const pct = Math.min(100, Math.max(0, dl.percent || 0));
    document.getElementById("gd-dl-fill").style.width = `${pct}%`;
    document.getElementById("gd-dl-text").textContent = `${pct.toFixed(1)}%${dl.speed ? ` • ${dl.speed}` : ""}`;
    playBtn.textContent = t("btn_cancel_dl");
  } else {
    dlBar.hidden = true;
    playBtn.textContent = item.installed ? t("btn_play") : t("btn_install");
  }

  applyPlatformAction(playBtn, item);
  const detailState = document.getElementById("gd-state");
  detailState.removeAttribute("title");
  if (windowsOnlyGame(item)) {
    dlBar.hidden = true;
    detailState.textContent = windowsOnlyLabel(item);
    detailState.title = windowsOnlyDescription(item);
    noteEl.textContent = item.note || windowsOnlyDescription(item);
    noteEl.hidden = false;
    if (!item.developer) document.getElementById("gd-dev").textContent = windowsOnlyLabel(item);
  }

  const isFav = favorites.has(item.id) || item.favorite;
  document.getElementById("gd-fav").textContent = isFav ? t("btn_favorited") : t("btn_fav");
  document.getElementById("gd-uninstall").hidden = !(
    item.installed && ["steam", "epic", "gog", "amazon", "manual"].includes(item.store)
  );

  const pt = formatPlaytime(item.playtime_minutes);
  const launches = localPlay[item.id] || 0;
  document.getElementById("gd-stat-playtime").textContent =
    pt || (launches ? `${launches}×` : "0m");
  document.getElementById("gd-stat-size").textContent =
    formatBytes(item.install_size) || (item.installed ? "—" : t("state_cloud"));
  const storesList = item.dupStores && item.dupStores.length > 1
    ? item.dupStores.map((s) => STORE_LABELS[s] || s).join(", ")
    : storeName;
  const statStore = document.getElementById("gd-stat-store");
  const detailStores = item.dupStores && item.dupStores.length > 1 ? item.dupStores : [item.store];
  statStore.innerHTML = detailStores.map((store) =>
    '<span class="store-detail-entry">' + storeLogoSvg(store, true) + escapeHtml(STORE_LABELS[store] || store) + '</span>'
  ).join("");
  statStore.title = storesList;
  document.getElementById("gd-stat-path").textContent =
    item.install_dir || (item.installed ? storeName : t("state_not_installed"));

  document.getElementById("gd-description").textContent =
    item.description || item.note || t("gd_no_desc");

  loadGameHltb(item, false);
  loadGameAchievements(item, false);
  loadGameScreenshots(item);
  window.OmniCloudSaves?.refreshDetail(item);

  const pdbEl = document.getElementById("gd-protondb");
  if (item.store === "steam" && item.store_id && invoke) {
    if (protonDbCache.has(item.store_id)) {
      const r = protonDbCache.get(item.store_id);
      pdbEl.textContent = `ProtonDB: ${r.tier.toUpperCase()}`;
      pdbEl.hidden = false;
    } else {
      pdbEl.hidden = true;
      try {
        const rating = await invoke("fetch_protondb", { appid: Number(item.store_id) });
        protonDbCache.set(item.store_id, rating);
        if (currentDetailGame?.id === item.id) {
          pdbEl.textContent = `ProtonDB: ${rating.tier.toUpperCase()}`;
          pdbEl.hidden = false;
        }
      } catch { /* ignore */ }
    }
  } else {
    pdbEl.hidden = true;
  }
}

document.getElementById("hero-play").addEventListener("click", playFocused);
document.getElementById("hero-details").addEventListener("click", () => openGameDetail(focusedItem()));
document.getElementById("hero-fav").addEventListener("click", toggleFavorite);
document.getElementById("hero-settings").addEventListener("click", openGameSettings);

document.getElementById("gd-back").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("gd-play").addEventListener("click", () => {
  if (!currentDetailGame) return;
  if (windowsOnlyGame(currentDetailGame)) playWindowsOnlyGame(currentDetailGame);
  else playFocused();
});
document.getElementById("gd-fav").addEventListener("click", () => {
  toggleFavorite();
  if (currentDetailGame) openGameDetail(currentDetailGame);
});
document.getElementById("gd-options").addEventListener("click", () => openGameSettings());
document.getElementById("gd-uninstall").addEventListener("click", async () => {
  if (!currentDetailGame || !invoke) return;
  try {
    toast(await invoke("uninstall_game", { id: currentDetailGame.id }));
    closeAllPanels();
    await loadLibrary(true);
  } catch (e) {
    toast(`Uninstall failed: ${e}`, true);
  }
});

// ---- Game Detail Insights: HLTB, Achievements & Screenshots ---------

const hltbCache = new Map();
const achievementsCache = new Map();
let currentDetailShots = [];
let lightboxIndex = 0;

function formatHltbSeconds(secs) {
  if (!secs || secs <= 0) return "—";
  if (secs < 3600) return `${Math.max(1, Math.round(secs / 60))}m`;
  const halfHours = Math.max(2, Math.round(secs / 1800));
  return halfHours % 2 === 0 ? `${halfHours / 2}h` : `${Math.floor(halfHours / 2)}.5h`;
}

function hltbSearchUrl(title) {
  return `https://howlongtobeat.com/?q=${encodeURIComponent(title || "")}`;
}

function renderHltbEntry(item, entry, unavailableMsg = "") {
  const status = document.getElementById("gd-hltb-status");
  const mainEl = document.getElementById("gd-hltb-main");
  const plusEl = document.getElementById("gd-hltb-plus");
  const compEl = document.getElementById("gd-hltb-complete");
  const linkBtn = document.getElementById("gd-hltb-link");
  if (!mainEl || !plusEl || !compEl) return;

  if (entry && (entry.main_seconds || entry.plus_seconds || entry.complete_seconds)) {
    mainEl.textContent = formatHltbSeconds(entry.main_seconds);
    plusEl.textContent = formatHltbSeconds(entry.plus_seconds);
    compEl.textContent = formatHltbSeconds(entry.complete_seconds);
    if (linkBtn) linkBtn.dataset.url = entry.url || hltbSearchUrl(item.title);
    if (status) status.hidden = true;
  } else {
    mainEl.textContent = "—";
    plusEl.textContent = "—";
    compEl.textContent = "—";
    if (linkBtn) linkBtn.dataset.url = hltbSearchUrl(item.title);
    if (status) {
      status.textContent = unavailableMsg || "No HowLongToBeat times available right now (offline or unmatched).";
      status.hidden = false;
    }
  }
}

async function loadGameHltb(item, forceRefresh = false) {
  const status = document.getElementById("gd-hltb-status");
  const linkBtn = document.getElementById("gd-hltb-link");
  if (linkBtn) linkBtn.dataset.url = hltbSearchUrl(item.title);

  if (!invoke) {
    renderHltbEntry(item, null, "HowLongToBeat times load in the desktop app.");
    return;
  }
  if (!forceRefresh && hltbCache.has(item.id)) {
    renderHltbEntry(item, hltbCache.get(item.id));
    return;
  }
  if (status) {
    status.textContent = "Checking HowLongToBeat…";
    status.hidden = false;
  }
  document.getElementById("gd-hltb-main").textContent = "…";
  document.getElementById("gd-hltb-plus").textContent = "…";
  document.getElementById("gd-hltb-complete").textContent = "…";
  try {
    const entry = await invoke("fetch_game_hltb", {
      title: item.title,
      forceRefresh,
    });
    hltbCache.set(item.id, entry || null);
    if (currentDetailGame?.id === item.id) {
      renderHltbEntry(item, entry || null);
    }
  } catch {
    if (currentDetailGame?.id === item.id) {
      renderHltbEntry(item, null);
    }
  }
}

function renderAchievementsSummary(summary) {
  const pill = document.getElementById("gd-ach-pill");
  const progWrap = document.getElementById("gd-ach-progress-wrap");
  const progFill = document.getElementById("gd-ach-progress-fill");
  const status = document.getElementById("gd-ach-status");
  const list = document.getElementById("gd-ach-list");
  if (!list) return;

  if (!summary || !summary.total) {
    if (pill) pill.hidden = true;
    if (progWrap) progWrap.hidden = true;
    list.innerHTML = "";
    if (status) {
      status.textContent = summary?.message || "No achievements available for this title.";
      status.hidden = false;
    }
    return;
  }

  const sourceLabel = ({
    steam_api: "Steam",
    gog_api: "GOG",
    epic_api: "Epic",
    retroachievements_api: "RetroAchievements",
    cache: t("ach_source_cache"),
  })[summary.source] || "";

  if (pill) {
    pill.textContent = `${summary.unlocked} / ${summary.total} · ${summary.percent}%${sourceLabel ? ` · ${sourceLabel}` : ""}`;
    pill.hidden = false;
  }
  if (progWrap && progFill) {
    progFill.style.width = `${Math.min(100, Math.max(0, summary.percent || 0))}%`;
    progWrap.hidden = false;
  }
  if (status) {
    if (summary.message) {
      status.textContent = summary.message;
      status.hidden = false;
    } else {
      status.hidden = true;
    }
  }

  list.innerHTML = summary.achievements
    .slice(0, 60)
    .map((a) => {
      const iconUrl = safeArtUrl(a.unlocked ? (a.icon || a.icon_gray || "") : (a.icon_gray || a.icon || ""));
      const iconHtml = iconUrl
        ? `<img class="gd-ach-icon" src="${escapeHtml(iconUrl)}" alt="" loading="lazy">`
        : `<div class="gd-ach-icon-fallback" aria-hidden="true">${a.unlocked ? "🏆" : "🔒"}</div>`;
      const parts = [];
      parts.push(a.unlocked ? t("ach_unlocked") : t("ach_locked"));
      if (a.unlocked && a.unlock_time) {
        try {
          parts.push(new Date(a.unlock_time * 1000).toLocaleDateString());
        } catch { /* ignore */ }
      }
      if (typeof a.global_percent === "number") {
        parts.push(`${a.global_percent.toFixed(1)}% ${t("ach_of_players")}`);
      }
      return `<div class="gd-ach-item ${a.unlocked ? "unlocked" : "locked"}">
        ${iconHtml}
        <div class="gd-ach-meta">
          <strong>${escapeHtml(a.name)}</strong>
          ${a.description ? `<p>${escapeHtml(a.description)}</p>` : ""}
          <span class="gd-ach-sub">${escapeHtml(parts.join(" · "))}</span>
        </div>
      </div>`;
    })
    .join("");
}

async function loadGameAchievements(item, forceRefresh = false) {
  const pill = document.getElementById("gd-ach-pill");
  const progWrap = document.getElementById("gd-ach-progress-wrap");
  const status = document.getElementById("gd-ach-status");
  const list = document.getElementById("gd-ach-list");
  if (!list) return;

  if (!invoke) {
    renderAchievementsSummary({ total: 0, message: "Achievements load in the desktop app." });
    return;
  }
  if (!forceRefresh && achievementsCache.has(item.id)) {
    renderAchievementsSummary(achievementsCache.get(item.id));
    return;
  }
  if (pill) pill.hidden = true;
  if (progWrap) progWrap.hidden = true;
  list.innerHTML = "";
  if (status) {
    status.textContent = t("ach_loading");
    status.hidden = false;
  }
  try {
    const summary = await invoke("fetch_game_achievements", {
      id: item.id,
      forceRefresh,
    });
    achievementsCache.set(item.id, summary);
    if (currentDetailGame?.id === item.id) {
      renderAchievementsSummary(summary);
    }
  } catch (e) {
    if (currentDetailGame?.id === item.id) {
      renderAchievementsSummary({ total: 0, message: String(e) });
    }
  }
}

function renderScreenshotsGrid(shots) {
  currentDetailShots = Array.isArray(shots) ? shots : [];
  const countEl = document.getElementById("gd-shots-count");
  const status = document.getElementById("gd-shots-status");
  const grid = document.getElementById("gd-shots-grid");
  if (!grid) return;

  if (!currentDetailShots.length) {
    if (countEl) countEl.hidden = true;
    grid.innerHTML = "";
    if (status) {
      status.textContent = "No local screenshots found yet. Capture in Steam or import one.";
      status.hidden = false;
    }
    return;
  }

  if (countEl) {
    countEl.textContent = String(currentDetailShots.length);
    countEl.hidden = false;
  }
  if (status) status.hidden = true;

  grid.innerHTML = currentDetailShots
    .map((s, idx) => {
      const url = safeArtUrl(s.url);
      if (!url) return "";
      return `<button type="button" class="gd-shot-btn" data-shot-idx="${idx}" aria-label="${escapeHtml(s.filename)}">
        <img src="${escapeHtml(url)}" alt="${escapeHtml(s.filename)}" loading="lazy">
        <span class="gd-shot-tag">${escapeHtml(s.source)}</span>
      </button>`;
    })
    .join("");

  grid.querySelectorAll(".gd-shot-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      openShotLightbox(Number(btn.dataset.shotIdx || 0));
    });
  });
}

async function loadGameScreenshots(item) {
  const status = document.getElementById("gd-shots-status");
  const grid = document.getElementById("gd-shots-grid");
  if (!grid) return;

  if (!invoke) {
    renderScreenshotsGrid([]);
    if (status) {
      status.textContent = "Local screenshots load in the desktop app.";
      status.hidden = false;
    }
    return;
  }
  grid.innerHTML = "";
  if (status) {
    status.textContent = "Scanning local screenshots…";
    status.hidden = false;
  }
  try {
    const shots = await invoke("list_game_screenshots", { id: item.id });
    if (currentDetailGame?.id === item.id) {
      renderScreenshotsGrid(shots);
    }
  } catch {
    if (currentDetailGame?.id === item.id) {
      renderScreenshotsGrid([]);
    }
  }
}

function syncShotLightbox() {
  if (!currentDetailShots.length) return;
  lightboxIndex = ((lightboxIndex % currentDetailShots.length) + currentDetailShots.length) % currentDetailShots.length;
  const shot = currentDetailShots[lightboxIndex];
  const img = document.getElementById("shot-lb-img");
  const cap = document.getElementById("shot-lb-caption");
  const cnt = document.getElementById("shot-lb-counter");
  const url = safeArtUrl(shot.url);
  if (img && url) {
    img.src = url;
    img.alt = shot.filename;
  }
  if (cap) {
    const dateStr = shot.modified_unix ? ` · ${new Date(shot.modified_unix * 1000).toLocaleDateString()}` : "";
    cap.textContent = `${shot.filename} (${shot.source})${dateStr}`;
  }
  if (cnt) {
    cnt.textContent = `${lightboxIndex + 1} / ${currentDetailShots.length}`;
  }
}

function openShotLightbox(index) {
  if (!currentDetailShots.length) return;
  lightboxIndex = index;
  const lb = document.getElementById("shot-lightbox");
  if (!lb) return;
  lb.hidden = false;
  syncShotLightbox();
  focusFirstControl(lb);
}

function moveShotLightbox(delta) {
  if (!currentDetailShots.length) return;
  lightboxIndex += delta;
  syncShotLightbox();
}

function closeShotLightbox() {
  const lb = document.getElementById("shot-lightbox");
  if (lb) lb.hidden = true;
}

document.getElementById("gd-hltb-refresh")?.addEventListener("click", () => {
  if (currentDetailGame) loadGameHltb(currentDetailGame, true);
});
document.getElementById("gd-hltb-link")?.addEventListener("click", async (e) => {
  const url = e.currentTarget?.dataset?.url;
  if (!url || !invoke) return;
  try {
    toast(await invoke("open_external_url", { url }));
  } catch (err) {
    toast(String(err), true);
  }
});
document.getElementById("gd-ach-refresh")?.addEventListener("click", () => {
  if (currentDetailGame) loadGameAchievements(currentDetailGame, true);
});
document.getElementById("gd-shots-import")?.addEventListener("click", async () => {
  if (!currentDetailGame || !invoke) return;
  try {
    const picked = await invoke("pick_image");
    if (!picked) return;
    await invoke("import_game_screenshot", { id: currentDetailGame.id, path: picked });
    toast("Screenshot imported!");
    await loadGameScreenshots(currentDetailGame);
  } catch (err) {
    toast(`Import failed: ${err}`, true);
  }
});
document.getElementById("shot-lb-prev")?.addEventListener("click", () => moveShotLightbox(-1));
document.getElementById("shot-lb-next")?.addEventListener("click", () => moveShotLightbox(1));
document.getElementById("shot-lb-close")?.addEventListener("click", closeShotLightbox);


const fetchArtBtn = document.getElementById("set-fetch-art");
if (fetchArtBtn) {
  fetchArtBtn.addEventListener("click", async () => {
    if (!invoke) {
      toast("Demo mode: automatic HD covers fetch in the installed app.");
      return;
    }
    fetchArtBtn.disabled = true;
    toast("Fetching missing HD covers in background…");
    try {
      toast(await invoke("auto_fetch_artwork", { maxGames: 60 }));
    } catch (e) {
      toast(String(e), true);
    } finally {
      fetchArtBtn.disabled = false;
    }
  });
}

document.getElementById("guide-home").addEventListener("click", () => {
  closeAllPanels();
  section = "recent";
  updateRailActive("guide-home");
  render();
});
const guideLibBtn = document.getElementById("guide-library");
if (guideLibBtn) {
  guideLibBtn.addEventListener("click", () => {
    closeAllPanels();
    section = "all";
    focusIndex = 0;
    updateRailActive("guide-library");
    render();
  });
}
document.getElementById("guide-stores").addEventListener("click", () => openStores(false));
document.getElementById("guide-downloads").addEventListener("click", openDownloads);
document.getElementById("guide-add").addEventListener("click", () => openStores(true));
document.getElementById("guide-updates").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("guide-advanced").addEventListener("click", () => {
  advanced = !advanced;
  localStorage.setItem("omniplay-advanced", advanced ? "1" : "0");
  if (advanced) {
    renderAdvanced();
    showOnlyPanel("advanced", "guide-advanced");
  } else {
    closeAllPanels();
    render();
  }
});
document.getElementById("guide-settings").addEventListener("click", openSettings);
document.getElementById("guide-fullscreen").addEventListener("click", toggleFullscreen);
document.getElementById("guide-minimize").addEventListener("click", () => windowCommand("window_minimize"));
document.getElementById("guide-quit").addEventListener("click", requestQuit);

document.getElementById("stores-toggle").addEventListener("click", () => openStores(false));
document.getElementById("add-game-toggle").addEventListener("click", () => openStores(true));
document.getElementById("downloads-pill").addEventListener("click", openDownloads);
document.getElementById("updates-toggle").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("mode-toggle").addEventListener("click", () => {
  advanced = !advanced;
  localStorage.setItem("omniplay-advanced", advanced ? "1" : "0");
  document.getElementById("mode-toggle").classList.toggle("active", advanced);
  if (advanced) {
    renderAdvanced();
    showOnlyPanel("advanced", "guide-advanced");
  } else {
    closeAllPanels();
    render();
  }
});
document.getElementById("settings-toggle").addEventListener("click", openSettings);
document.getElementById("empty-stores").addEventListener("click", () => openStores(false));

document.getElementById("win-minimize").addEventListener("click", () => windowCommand("window_minimize"));
document.getElementById("win-fullscreen").addEventListener("click", toggleFullscreen);
document.getElementById("win-close").addEventListener("click", requestQuit);
document.getElementById("quit-cancel").addEventListener("click", closeQuitDialog);
document.getElementById("quit-confirm").addEventListener("click", quitNow);

document.getElementById("stores-rescan").addEventListener("click", () => rescanStores(true));
document.getElementById("stores-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("downloads-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("updates-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("advanced-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("feature-close").addEventListener("click", () => {
  document.getElementById("feature-panel").hidden = true;
});
document.getElementById("settings-close-panel").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("settings-close").addEventListener("click", () => { closeAllPanels(); render(); });

document.getElementById("search").addEventListener("input", (e) => {
  searchText = e.target.value;
  focusRow = 0;
  focusIndex = 0;
  render();
});

document.getElementById("manual-add").addEventListener("click", async () => {
  const title = document.getElementById("manual-title").value.trim();
  const executable = document.getElementById("manual-executable").value.trim();
  const profile = document.getElementById("manual-profile").value;
  const status = document.getElementById("manual-status");
  if (!invoke) {
    status.textContent = "Demo mode: manual games save in the installed app.";
    return;
  }
  try {
    const message = await invoke("add_manual_game", { title, executable, profile });
    status.textContent = message;
    toast(message);
    document.getElementById("manual-title").value = "";
    document.getElementById("manual-executable").value = "";
    await loadLibrary(false);
  } catch (e) {
    status.textContent = String(e);
    toast(String(e));
  }
});

document.getElementById("settings-upscaler").addEventListener("change", updateOptiscalerWarning);

document.getElementById("settings-save").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  const upscaler = document.getElementById("settings-upscaler").value;
  const ack = document.getElementById("settings-optiscaler-ack").checked;
  if (upscaler === "optiscaler" && !ack) {
    toast("Please confirm the anti-cheat warning before enabling OptiScaler.");
    return;
  }
  const fpsRaw = Number(document.getElementById("settings-fps-cap").value);
  const perfProfile = document.getElementById("settings-perf-profile").value || null;
  const qualityNum = Number(document.getElementById("settings-quality").value);
  const renderRes = document.getElementById("settings-render").value.trim();
  const customPrefix = document.getElementById("settings-prefix").value.trim();
  const options = {
    proton: document.getElementById("settings-proton").value || null,
    args: document.getElementById("settings-options").value.trim(),
    env: document.getElementById("settings-env").value,
    gamemode: document.getElementById("settings-gamemode").checked,
    mangohud: document.getElementById("settings-mangohud").checked,
    gamescope: document.getElementById("settings-gamescope").checked || upscaler === "gamescope-fsr",
    gamescope_resolution: document.getElementById("settings-output").value.trim(),
    offline: document.getElementById("settings-offline").checked,
    perf_profile: perfProfile,
    tdp_watts: window.OmniPlayHandheldHw ? window.OmniPlayHandheldHw.readGameTdpInput() : null,
    fps_cap: Number.isFinite(fpsRaw) && fpsRaw > 0 ? fpsRaw : null,
    upscaler: upscaler === "none" ? null : upscaler,
    render_resolution: renderRes,
    upscale_quality: Number.isFinite(qualityNum) ? qualityNum : null,
    custom_prefix: customPrefix,
    controller_profile:
      document.getElementById("settings-ctrl-mode")?.value === "custom"
        ? normalizeControllerProfile(perGameCtrlState.profile, currentSettingsGame.id)
        : null,
  };
  gameSettings[currentSettingsGame.id] = {
    proton: options.proton || "",
    options: options.args,
    prefix: customPrefix,
    perfProfile: perfProfile || "",
    tdpWatts: options.tdp_watts || "",
    fpsCap: options.fps_cap || "",
    upscaler,
    quality: qualityNum,
    render: renderRes,
    output: options.gamescope_resolution,
    optiscalerAck: ack,
    controllerProfile: options.controller_profile,
  };
  localStorage.setItem("omniplay-game-settings", JSON.stringify(gameSettings));
  if (invoke) {
    try {
      toast(await invoke("save_game_options", { id: currentSettingsGame.id, options }));
    } catch (e) {
      toast(String(e));
      return;
    }
  } else {
    toast("Game settings saved.");
  }
  closeAllPanels();
  render();
});

document.getElementById("settings-uninstall").addEventListener("click", async () => {
  if (!currentSettingsGame || !invoke) return;
  try {
    toast(await invoke("uninstall_game", { id: currentSettingsGame.id }));
    closeAllPanels();
    await loadLibrary(true);
  } catch (e) {
    toast(`Uninstall failed: ${e}`);
  }
});

// Settings categories & bindings
document.querySelectorAll("#settings-nav button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const cat = btn.dataset.cat;
    document.querySelectorAll("#settings-nav button").forEach((b) => b.classList.toggle("active", b === btn));
    document.querySelectorAll(".settings-page").forEach((p) => { p.hidden = p.dataset.page !== cat || p.dataset.unsupported === "1"; });
  });
});

function bindSetting(id, key, parse = (el) => (el.type === "checkbox" ? el.checked : el.value), after) {
  const el = document.getElementById(id);
  if (!el) return;
  if (el.type === "checkbox") el.checked = !!settings[key];
  else el.value = settings[key] ?? "";
  el.addEventListener("change", () => {
    settings[key] = parse(el);
    saveSettings();
    applySettings();
    if (after) after(settings[key]);
  });
}

bindSetting("set-language", "language", undefined, () => {
  render();
  updateGamingPill(gamingModeActive);
  if (!document.getElementById("stores").hidden) renderStores();
});
bindSetting("set-start-fullscreen", "startFullscreen", undefined, async (value) => {
  if (invoke) {
    try { await invoke("window_set_fullscreen", { fullscreen: value }); } catch (e) { toast(String(e)); }
  }
});
bindSetting("set-confirm-quit", "confirmQuit");
bindSetting("set-advanced-default", "advancedDefault");
bindSetting("set-theme", "theme");
bindSetting("set-tile-size", "tileSize");
bindSetting("set-backdrop", "backdrop");
bindSetting("set-animations", "animations");
bindSetting("set-show-clock", "showClock");
bindSetting("set-hide-not-installed", "hideNotInstalled", undefined, () => render());
bindSetting("set-only-playable", "onlyPlayable", undefined, (value) => setOnlyPlayable(value));
applyPlatformNotices();
bindSetting("set-download-limit", "downloadLimit", (el) => Number(el.value) || 0);
bindSetting("set-download-parallel", "downloadParallel", (el) => Number(el.value) || 2);
bindSetting("set-download-pause-play", "downloadPausePlay");
bindSetting("set-proton-default", "protonDefault", undefined, () => syncRustConfig());
bindSetting("set-umu", "umu");

document.getElementById("set-download-save").addEventListener("click", async () => {
  settings.downloadDir = document.getElementById("set-download-dir").value.trim();
  saveSettings();
  await syncRustConfig();
  toast("Install folder saved.");
});

// Invisible Steam & SteamCMD settings bindings
for (const id of [
  "set-steam-bg-enabled",
  "set-steam-bg-startup",
  "set-steam-bg-shutdown",
  "set-steam-bg-close-game",
  "set-steamcmd-enabled",
]) {
  document.getElementById(id)?.addEventListener("change", async () => {
    await syncRustConfig();
    await refreshSteamStatus();
  });
}

document.getElementById("set-steamcmd-save")?.addEventListener("click", async () => {
  await syncRustConfig();
  await refreshSteamStatus();
  toast("Steam settings saved.");
});

document.getElementById("set-steamcmd-user")?.addEventListener("change", async () => {
  await syncRustConfig();
});

document.getElementById("set-steamcmd-browse")?.addEventListener("click", async () => {
  if (!invoke) {
    toast("File picker works in the installed app.");
    return;
  }
  try {
    const picked = await invoke("pick_executable");
    if (picked?.path) {
      document.getElementById("set-steamcmd-path").value = picked.path;
      await syncRustConfig();
      await refreshSteamStatus();
      toast("SteamCMD path saved.");
    }
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-steam-start")?.addEventListener("click", async () => {
  if (!invoke) {
    toast("Invisible Steam works in the installed app.");
    return;
  }
  toast("Starting Steam silently in the background…");
  try {
    const st = await invoke("steam_start_hidden");
    applySteamStatusUi(st);
    toast("Steam is running in the background.");
  } catch (e) {
    toast(String(e));
    await refreshSteamStatus();
  }
});

document.getElementById("set-steam-stop")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const st = await invoke("steam_shutdown");
    applySteamStatusUi(st);
    toast("Steam shut down.");
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-steam-refresh")?.addEventListener("click", async () => {
  await refreshSteamStatus();
});

document.getElementById("set-steamcmd-login")?.addEventListener("click", async () => {
  await syncRustConfig();
  if (!invoke) {
    toast("SteamCMD login terminal works in the installed app.");
    return;
  }
  try {
    const msg = await invoke("steamcmd_open_login");
    toast(msg);
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-text-size").value = String(textScaleIndex);
document.getElementById("set-text-size").addEventListener("change", (e) => {
  textScaleIndex = Number(e.target.value) || 0;
  applyTextScale();
});

const dzEl = document.getElementById("set-deadzone");
dzEl.value = String(settings.deadzone);
document.getElementById("set-deadzone-value").textContent = Number(settings.deadzone).toFixed(2);
dzEl.addEventListener("input", () => {
  settings.deadzone = Number(dzEl.value);
  document.getElementById("set-deadzone-value").textContent = settings.deadzone.toFixed(2);
  saveSettings();
});

for (const btn of ["a", "b", "x", "y"]) {
  const sel = document.getElementById(`map-${btn}`);
  sel.value = settings.mapping[btn] || SETTINGS_DEFAULTS.mapping[btn];
  sel.addEventListener("change", () => {
    settings.mapping[btn] = sel.value;
    saveSettings();
  });
}

document.getElementById("set-vibrate").addEventListener("click", () => {
  const pad = [...(navigator.getGamepads?.() || [])].find(Boolean);
  if (pad?.vibrationActuator) {
    pad.vibrationActuator.playEffect("dual-rumble", { duration: 240, strongMagnitude: 0.5, weakMagnitude: 0.4 });
    toast("Controller vibrated.");
  } else {
    toast("No controller with rumble detected.");
  }
});

async function refreshRetroAchievementsSettings() {
  const userEl = document.getElementById("set-ra-username");
  const keyEl = document.getElementById("set-ra-api-key");
  const statusEl = document.getElementById("set-ra-status");
  if (!userEl || !keyEl) return;
  userEl.placeholder = t("set_ra_user_ph");
  keyEl.placeholder = t("set_ra_key_ph");
  if (!invoke) {
    if (statusEl) statusEl.textContent = t("set_ra_not_configured");
    return;
  }
  try {
    const st = await invoke("get_retroachievements_status");
    userEl.value = st.username || "";
    keyEl.value = "";
    keyEl.placeholder = st.configured ? t("set_ra_key_saved_ph") : t("set_ra_key_ph");
    if (statusEl) {
      statusEl.textContent = st.configured
        ? `${t("set_ra_configured")} ${st.username}`
        : t("set_ra_not_configured");
    }
  } catch { /* ignore */ }
}

document.getElementById("set-ra-save")?.addEventListener("click", async () => {
  if (!invoke) return;
  const username = document.getElementById("set-ra-username")?.value?.trim() || "";
  const apiKey = document.getElementById("set-ra-api-key")?.value?.trim() || "";
  try {
    await invoke("save_retroachievements_credentials", { username, apiKey, clear: false });
    achievementsCache.clear();
    await refreshRetroAchievementsSettings();
    toast(t("set_ra_saved_toast"));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-ra-clear")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    await invoke("save_retroachievements_credentials", { username: "", apiKey: "", clear: true });
    achievementsCache.clear();
    await refreshRetroAchievementsSettings();
    toast(t("set_ra_cleared_toast"));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-ra-user-osk")?.addEventListener("click", () => {
  openOsk(document.getElementById("set-ra-username"));
});
document.getElementById("set-ra-key-osk")?.addEventListener("click", () => {
  openOsk(document.getElementById("set-ra-api-key"));
});

document.getElementById("set-open-stores").addEventListener("click", () => openStores(false));
document.getElementById("set-rescan").addEventListener("click", () => rescanStores(true));
document.getElementById("set-scan-add").addEventListener("click", async () => {
  const input = document.getElementById("set-scan-folder");
  const folder = input.value.trim();
  if (!folder) return;
  if (!settings.scanFolders.includes(folder)) {
    settings.scanFolders.push(folder);
    saveSettings();
    await syncRustConfig();
    renderScanFolders();
    loadLibrary(false);
  }
  input.value = "";
});

document.getElementById("set-install-ge").addEventListener("click", async () => {
  const btn = document.getElementById("set-install-ge");
  const status = document.getElementById("set-ge-status");
  if (!invoke) {
    toast("Demo mode: GE-Proton downloads in the installed Linux app.");
    return;
  }
  btn.disabled = true;
  status.textContent = "Downloading & verifying latest GE-Proton…";
  try {
    const msg = await invoke("install_ge_proton");
    status.textContent = msg;
    toast(msg);
    await refreshSettingsDynamic();
  } catch (e) {
    status.textContent = String(e);
    toast(`GE-Proton install failed: ${e}`);
  } finally {
    btn.disabled = false;
  }
});

document.getElementById("set-autostart").addEventListener("change", async (e) => {
  if (!invoke) return;
  try {
    const val = await invoke("autostart_set", { enabled: e.target.checked });
    e.target.checked = val;
    autostartToggle.checked = val;
  } catch (err) {
    toast(String(err));
  }
});

autostartToggle.addEventListener("change", async () => {
  if (!invoke) return;
  try {
    const val = await invoke("autostart_set", { enabled: autostartToggle.checked });
    autostartToggle.checked = val;
    document.getElementById("set-autostart").checked = val;
  } catch (err) {
    toast(String(err));
  }
});

updateChannel.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-channel", updateChannel.value);
  document.getElementById("set-update-channel").value = updateChannel.value;
});
document.getElementById("set-update-channel").value = updateChannel.value;
document.getElementById("set-update-channel").addEventListener("change", (e) => {
  updateChannel.value = e.target.value;
  localStorage.setItem("omniplay-update-channel", updateChannel.value);
});

updateAuto.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-auto", updateAuto.checked ? "1" : "0");
  document.getElementById("set-update-auto").checked = updateAuto.checked;
});
document.getElementById("set-update-auto").checked = updateAuto.checked;
document.getElementById("set-update-auto").addEventListener("change", (e) => {
  updateAuto.checked = e.target.checked;
  localStorage.setItem("omniplay-update-auto", updateAuto.checked ? "1" : "0");
});

document.getElementById("update-check").addEventListener("click", () => checkForUpdates(true));
document.getElementById("set-update-check").addEventListener("click", () => checkForUpdates(true));
async function runInstallUpdate() {
  if (!invoke) return;
  const bar1 = document.getElementById("update-progress");
  const bar2 = document.getElementById("set-update-progress");
  if (bar1) bar1.hidden = false;
  if (bar2) bar2.hidden = false;
  try {
    toast("Downloading & installing update…");
    await invoke("install_update", { channel: updateChannel.value });
  } catch (e) {
    toast(`Update install failed: ${e}`, true);
  }
}

document.getElementById("update-install").addEventListener("click", runInstallUpdate);
const setUpdateInstallBtn = document.getElementById("set-update-install");
if (setUpdateInstallBtn) setUpdateInstallBtn.addEventListener("click", runInstallUpdate);
document.getElementById("update-banner-open").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("update-banner-dismiss").addEventListener("click", () => {
  document.getElementById("update-banner").hidden = true;
});

document.getElementById("set-reset").addEventListener("click", () => {
  localStorage.removeItem("omniplay-settings");
  settings = { ...SETTINGS_DEFAULTS, mapping: { ...SETTINGS_DEFAULTS.mapping } };
  applySettings();
  renderScanFolders();
  toast("All UI settings reset.");
});

// ---- Tauri events ---------------------------------------------------

if (listen) {
  listen("backend-progress", (event) => {
    const { store, downloaded, total } = event.payload || {};
    const bar = document.querySelector(`[data-store-progress="${store}"]`);
    if (bar && total > 0) {
      bar.hidden = false;
      bar.value = Math.round((downloaded * 100) / total);
    }
  });

  listen("store-auth", async (event) => {
    const { store, status, message } = event.payload || {};
    if (message) toast(message);
    const st = document.getElementById("stores-status");
    if (st && message) {
      st.hidden = false;
      st.textContent = message;
    }
    if (status === "connected") {
      await loadLibrary(true);
      renderStores();
    } else if (status === "error") {
      renderStores();
    }
  });

  listen("download-progress", async (event) => {
    const payload = event.payload || {};
    if (!payload.id) return;
    activeDownloads.set(payload.id, payload);
    updateDownloadIndicators();
    if (payload.status === "done") {
      toast(payload.message || `${payload.title} installed!`);
      await loadLibrary(true);
    } else if (payload.status === "error") {
      toast(`Download failed (${payload.title}): ${payload.message || "error"}`);
    } else if (payload.status === "cancelled") {
      toast(payload.message || `Cancelled ${payload.title}.`);
    }
  });

  listen("steam-status", (event) => {
    if (event.payload) applySteamStatusUi(event.payload);
  });

  listen("artwork-updated", (event) => {
    const { id, cover, banner, hero } = event.payload || {};
    const g = games.find((x) => x.id === id);
    if (!g) return;
    if (cover) g.cover = cover;
    if (banner) g.banner = banner;
    if (hero) g.hero = hero;
    if (!openPanel()) render();
    else if (currentDetailGame?.id === id && !document.getElementById("game-detail").hidden) {
      openGameDetail(g);
    }
  });

  listen("update-progress", (event) => {
    const { downloaded, total, finished } = event.payload || {};
    for (const id of ["update-progress", "set-update-progress"]) {
      const bar = document.getElementById(id);
      if (!bar) continue;
      bar.hidden = false;
      if (finished) bar.value = 100;
      else if (total) bar.value = Math.round((downloaded * 100) / total);
    }
  });
}

// ---- Keyboard & Gamepad navigation ----------------------------------

document.addEventListener("keydown", (e) => {
  const tag = document.activeElement?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    if (e.key === "Escape") {
      document.activeElement.blur();
      back();
    }
    return;
  }
  if (e.key === "/") {
    e.preventDefault();
    document.getElementById("search").focus();
    return;
  }
  if (e.key === "Escape" || e.key === "Backspace") {
    e.preventDefault();
    back();
    return;
  }
  const llm = document.getElementById("launch-log-modal");
  if (llm && !llm.hidden) {
    handleLaunchLogKey(e);
    return;
  }
  const lb = document.getElementById("shot-lightbox");
  if (lb && !lb.hidden) {
    if (e.key === "ArrowRight") { e.preventDefault(); moveShotLightbox(1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); moveShotLightbox(-1); }
    return;
  }
  const sw = document.getElementById("switcher-overlay");
  if (sw && !sw.hidden) {
    if (e.key === "ArrowRight") { e.preventDefault(); moveSwitcher(1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); moveSwitcher(-1); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); activateSwitcherCard(); }
    else if (e.key === "x" || e.key === "X") { e.preventDefault(); closeRunningFromSwitcher(); }
    else if (e.key === "Tab") { e.preventDefault(); sw.hidden = true; }
    return;
  }
  if (activeModalOrPanel()) {
    if (["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)) {
      e.preventDefault();
      movePanelFocus(e.key);
    }
    return;
  }
  if (e.key === "ArrowRight") { e.preventDefault(); move(1, 0); }
  else if (e.key === "ArrowLeft") { e.preventDefault(); move(-1, 0); }
  else if (e.key === "ArrowDown") { e.preventDefault(); move(0, 1); }
  else if (e.key === "ArrowUp") { e.preventDefault(); move(0, -1); }
  else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); playUiSound("select"); playFocused(); }
  else if (e.key === "f" || e.key === "F") { playUiSound("move"); toggleFavorite(); }
  else if (e.key === "i" || e.key === "I") { playUiSound("select"); openGameDetail(); }
  else if (e.key === "s" || e.key === "S") { playUiSound("select"); openGameSettings(); }
  else if (e.key === "g" || e.key === "G") { playUiSound("select"); openQuickPanel(); }
  else if (e.key === "Tab") { e.preventDefault(); playUiSound("select"); openAppSwitcher(); }
  else if (e.key === "F10") { e.preventDefault(); toggleBigPicture(); }
});

// ---- Subtle Console UI Sounds (Web Audio API) -----------------------

let audioCtx = null;
function triggerNavHaptic(kind) {
  if (!settings.navHaptics) return;
  try {
    const pad = [...(navigator.getGamepads?.() || [])].find(Boolean);
    if (!pad?.vibrationActuator) return;
    const isSelect = kind === "select";
    pad.vibrationActuator.playEffect("dual-rumble", {
      duration: isSelect ? 32 : 16,
      strongMagnitude: isSelect ? 0.22 : 0.08,
      weakMagnitude: isSelect ? 0.28 : 0.12,
    }).catch(() => {});
  } catch { /* ignore */ }
}

function playUiSound(kind) {
  triggerNavHaptic(kind);
  if (!settings.uiSounds) return;
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!audioCtx) audioCtx = new Ctx();
    const osc = audioCtx.createOscillator();
    const gain = audioCtx.createGain();
    osc.type = "sine";
    const now = audioCtx.currentTime;
    const freq = kind === "select" ? 560 : kind === "back" ? 310 : 430;
    osc.frequency.setValueAtTime(freq, now);
    osc.frequency.exponentialRampToValueAtTime(freq * (kind === "back" ? 0.78 : 1.15), now + 0.055);
    gain.gain.setValueAtTime(0.035, now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.065);
    osc.connect(gain);
    gain.connect(audioCtx.destination);
    osc.start(now);
    osc.stop(now + 0.07);
  } catch { /* ignore autoplay restrictions */ }
}

// ---- Dynamic Controller Glyphs (Xbox / PlayStation / Nintendo) ------

let detectedPadKind = "xbox";
function applyControllerGlyphs() {
  const mode = settings.glyphs === "auto" ? detectedPadKind : settings.glyphs;
  const labels =
    mode === "playstation"
      ? { a: "✕", b: "○", x: "□", y: "△" }
      : mode === "nintendo"
        ? { a: "B", b: "A", x: "Y", y: "X" }
        : { a: "A", b: "B", x: "X", y: "Y" };
  const map = [
    [".xb-a", labels.a],
    [".xb-b", labels.b],
    [".xb-x", labels.x],
    [".xb-y", labels.y],
  ];
  for (const [sel, text] of map) {
    const el = document.querySelector(sel);
    if (el) el.textContent = text;
  }
  refreshControllerEditorLabels();
}

// ---- Per-Game & Global Controller Remapping -------------------------

const CONTROLLER_BUTTONS = [
  ["a", "A"],
  ["b", "B"],
  ["x", "X"],
  ["y", "Y"],
  ["lb", "LB"],
  ["rb", "RB"],
  ["lt", "LT"],
  ["rt", "RT"],
  ["back1", "Back 1 (M1 / L4)"],
  ["back2", "Back 2 (M2 / R4)"],
  ["dpad-up", "D-Pad Up"],
  ["dpad-down", "D-Pad Down"],
  ["dpad-left", "D-Pad Left"],
  ["dpad-right", "D-Pad Right"],
  ["start", "Start / Menu"],
  ["select", "Select / View"],
  ["left-stick-click", "Left Stick (L3)"],
  ["right-stick-click", "Right Stick (R3)"],
];

let controllerPresets = [
  { id: "default", name: "Default (Standard)", description: "Standard layout with no button remaps." },
  { id: "nintendo", name: "Nintendo Swap (A/B & X/Y)", description: "Swaps A with B and X with Y." },
  { id: "bumper-jumper", name: "Bumper Jumper", description: "Swaps A and LB; maps Back 1 to A and Back 2 to B." },
  { id: "tactical", name: "Tactical (Crouch on R3)", description: "Swaps Right Stick Click (R3) with B." },
  { id: "back-paddles", name: "Handheld Back Paddles", description: "Maps Back 1 to A and Back 2 to B." },
  { id: "ally-x-fps", name: "ROG Ally X FPS (M1/M2 + Gyro Aim)", description: "Maps M1 to A, M2 to B, and enables gyro-to-mouse while holding LT." },
  { id: "inverted-camera", name: "Inverted Camera (Right Y)", description: "Inverts Right Stick vertical axis." },
];

function createDefaultControllerProfile(gameId = "") {
  return {
    game_id: gameId,
    name: "Default",
    remap: {},
    invert_left_y: false,
    invert_right_y: false,
    deadzone: 0.1,
    turbo: [],
    gyro: window.OmniPlayHandheldHw
      ? window.OmniPlayHandheldHw.defaultGyro()
      : { enabled: false, mode: "off", activation: "left-trigger", sensitivity: 1.0, deadzone: 0.05, invert_x: false, invert_y: false, smoothing: 0.2 },
  };
}

function normalizeControllerProfile(raw, gameId = "") {
  const base = createDefaultControllerProfile(gameId);
  if (!raw || typeof raw !== "object") return base;
  const remap = {};
  if (raw.remap && typeof raw.remap === "object") {
    for (const [phys, virt] of Object.entries(raw.remap)) {
      if (phys && virt && phys !== virt) remap[phys] = virt;
    }
  }
  const dzNum = Number(raw.deadzone);
  const deadzone = Number.isFinite(dzNum) ? Math.max(0, Math.min(0.5, Math.round(dzNum * 20) / 20)) : 0.1;
  const turbo = Array.isArray(raw.turbo)
    ? [...new Set(raw.turbo.filter((b) => typeof b === "string" && b))]
    : [];
  const invert_left_y = !!raw.invert_left_y;
  const invert_right_y = !!raw.invert_right_y;
  const gyro = window.OmniPlayHandheldHw
    ? window.OmniPlayHandheldHw.normalizeGyro(raw.gyro)
    : (raw.gyro && typeof raw.gyro === "object" ? raw.gyro : base.gyro);
  const gyroDefault = !gyro.enabled;
  const isDefault =
    Object.keys(remap).length === 0 &&
    !invert_left_y &&
    !invert_right_y &&
    turbo.length === 0 &&
    gyroDefault &&
    Math.abs(deadzone - 0.1) < 0.001;
  const trimmedName = typeof raw.name === "string" ? raw.name.trim() : "";
  return {
    game_id: gameId || raw.game_id || "",
    name: trimmedName || (isDefault ? "Default" : "Custom"),
    remap,
    invert_left_y,
    invert_right_y,
    deadzone,
    turbo,
    gyro,
  };
}

function isIdentityControllerProfile(profile) {
  if (!profile) return true;
  const p = normalizeControllerProfile(profile, profile.game_id || "");
  return (
    Object.keys(p.remap).length === 0 &&
    !p.invert_left_y &&
    !p.invert_right_y &&
    p.turbo.length === 0 &&
    !(p.gyro && p.gyro.enabled) &&
    Math.abs(p.deadzone - 0.1) < 0.001
  );
}

function summarizeControllerProfile(profile) {
  if (!profile || isIdentityControllerProfile(profile)) return "Standard";
  const p = normalizeControllerProfile(profile, profile.game_id || "");
  const parts = [];
  const remapCount = Object.keys(p.remap).length;
  if (remapCount) parts.push(`${remapCount} remap${remapCount === 1 ? "" : "s"}`);
  if (p.invert_left_y) parts.push("Inv L-Y");
  if (p.invert_right_y) parts.push("Inv R-Y");
  if (Math.abs(p.deadzone - 0.1) >= 0.001) parts.push(`DZ ${p.deadzone.toFixed(2)}`);
  if (p.turbo.length) parts.push(`${p.turbo.length} turbo`);
  if (p.gyro && p.gyro.enabled) parts.push(`Gyro (${p.gyro.mode})`);
  const label = p.name && p.name !== "Default" && p.name !== "Custom" ? `${p.name} · ` : "";
  return label + (parts.length ? parts.join(", ") : "Custom");
}

function controllerButtonLabel(id) {
  const mode = settings.glyphs === "auto" ? detectedPadKind : settings.glyphs;
  if (mode === "playstation") {
    if (id === "a") return "✕ (Cross)";
    if (id === "b") return "○ (Circle)";
    if (id === "x") return "□ (Square)";
    if (id === "y") return "△ (Triangle)";
    if (id === "lb") return "L1";
    if (id === "rb") return "R1";
    if (id === "lt") return "L2";
    if (id === "rt") return "R2";
  } else if (mode === "nintendo") {
    if (id === "a") return "B (Bottom)";
    if (id === "b") return "A (Right)";
    if (id === "x") return "Y (Left)";
    if (id === "y") return "X (Top)";
    if (id === "lb") return "L";
    if (id === "rb") return "R";
    if (id === "lt") return "ZL";
    if (id === "rt") return "ZR";
  }
  const found = CONTROLLER_BUTTONS.find(([k]) => k === id);
  return found ? found[1] : id;
}

function buildLocalPresetProfile(gameId, presetId) {
  const p = createDefaultControllerProfile(gameId);
  if (presetId === "nintendo") {
    p.name = "Nintendo Swap (A/B & X/Y)";
    p.remap = { a: "b", b: "a", x: "y", y: "x" };
  } else if (presetId === "bumper-jumper") {
    p.name = "Bumper Jumper";
    p.remap = { lb: "a", a: "lb", back1: "a", back2: "b" };
  } else if (presetId === "tactical") {
    p.name = "Tactical (Crouch on R3)";
    p.remap = { "right-stick-click": "b", b: "right-stick-click" };
  } else if (presetId === "back-paddles") {
    p.name = "Handheld Back Paddles";
    p.remap = { back1: "a", back2: "b" };
  } else if (presetId === "ally-x-fps") {
    p.name = "ROG Ally X FPS (M1/M2 + Gyro Aim)";
    p.remap = { back1: "a", back2: "b" };
    p.gyro = { ...p.gyro, enabled: true, mode: "mouse", activation: "left-trigger", sensitivity: 1.25 };
  } else if (presetId === "inverted-camera") {
    p.name = "Inverted Camera (Right Y)";
    p.invert_right_y = true;
  }
  return p;
}

async function resolvePresetProfile(gameId, presetId) {
  if (invoke) {
    try {
      const fromCore = await invoke("controller_preset_profile", {
        gameId,
        presetId,
      });
      if (fromCore) return normalizeControllerProfile(fromCore, gameId);
    } catch { /* fall back to local preset */ }
  }
  return buildLocalPresetProfile(gameId, presetId);
}

let globalDefaultControllerProfile = null;
try {
  const savedGlobal = localStorage.getItem("omniplay-default-controller-profile");
  if (savedGlobal) {
    const parsed = JSON.parse(savedGlobal);
    if (parsed) globalDefaultControllerProfile = normalizeControllerProfile(parsed, "default");
  }
} catch { /* ignore */ }

const globalCtrlState = {
  profile: globalDefaultControllerProfile
    ? normalizeControllerProfile(globalDefaultControllerProfile, "default")
    : createDefaultControllerProfile("default"),
};
const perGameCtrlState = {
  gameId: "",
  profile: createDefaultControllerProfile(""),
};

function renderControllerEditor(container, stateObj, { onChange, gameId }) {
  if (!container) return;
  const profile = normalizeControllerProfile(stateObj.profile, gameId);
  stateObj.profile = profile;

  const presetOptions = controllerPresets
    .map((p) => `<option value="${escapeHtml(p.id)}">${escapeHtml(p.name)}</option>`)
    .join("");

  const rowsHtml = CONTROLLER_BUTTONS.map(([physId]) => {
    const mapped = profile.remap[physId] || physId;
    const isRemapped = mapped !== physId;
    const isTurbo = profile.turbo.includes(physId);
    const targetOptions = [
      `<option value="${escapeHtml(physId)}"${!isRemapped ? " selected" : ""}>Default (${escapeHtml(controllerButtonLabel(physId))})</option>`,
      ...CONTROLLER_BUTTONS.filter(([k]) => k !== physId).map(
        ([k]) => `<option value="${escapeHtml(k)}"${mapped === k ? " selected" : ""}>→ ${escapeHtml(controllerButtonLabel(k))}</option>`
      ),
    ].join("");
    return `
      <div class="ctrl-row${isRemapped ? " remapped" : ""}" data-phys="${escapeHtml(physId)}">
        <span class="ctrl-phys-label" title="${escapeHtml(controllerButtonLabel(physId))}">${escapeHtml(controllerButtonLabel(physId))}</span>
        <select class="ctrl-map-select" data-phys="${escapeHtml(physId)}" aria-label="Remap ${escapeHtml(controllerButtonLabel(physId))}">
          ${targetOptions}
        </select>
        <button type="button" class="ctrl-turbo-btn" data-phys="${escapeHtml(physId)}" aria-pressed="${isTurbo ? "true" : "false"}" title="Toggle Turbo auto-repeat">Turbo</button>
      </div>`;
  }).join("");

  if (window.OmniPlayHandheldHw) {
    const hwScope = gameId ? "game" : "global";
    window.OmniPlayHandheldHw.syncGyroEditor(hwScope, profile.gyro);
    window.OmniPlayHandheldHw.onGyroChange(hwScope, (gyro) => {
      stateObj.profile.gyro = gyro;
      onChange();
    });
  }
  container.innerHTML = `
    <div class="ctrl-toolbar">
      <select class="ctrl-preset-select" aria-label="Controller preset">${presetOptions}</select>
      <button type="button" class="btn-ghost ctrl-apply-preset">Apply preset</button>
      <button type="button" class="btn-ghost ctrl-reset-btn">Reset</button>
    </div>
    <div class="ctrl-axes-row">
      <div class="ctrl-dz-wrap">
        <span class="setting-label">Stick deadzone (0.00 – 0.50)</span>
        <div class="ctrl-dz-stepper">
          <button type="button" class="btn-ghost ctrl-step-btn ctrl-dz-dec" aria-label="Decrease deadzone">−</button>
          <input type="range" class="ctrl-dz-range" min="0" max="0.5" step="0.05" value="${profile.deadzone.toFixed(2)}" aria-label="Stick deadzone">
          <button type="button" class="btn-ghost ctrl-step-btn ctrl-dz-inc" aria-label="Increase deadzone">+</button>
          <span class="ctrl-dz-val">${profile.deadzone.toFixed(2)}</span>
        </div>
      </div>
      <div class="ctrl-invert-wrap">
        <label><input type="checkbox" class="ctrl-inv-ly"${profile.invert_left_y ? " checked" : ""}> Invert Left Stick Y</label>
        <label><input type="checkbox" class="ctrl-inv-ry"${profile.invert_right_y ? " checked" : ""}> Invert Right Stick Y</label>
      </div>
    </div>
    <div class="ctrl-button-grid">${rowsHtml}</div>`;

  const presetSel = container.querySelector(".ctrl-preset-select");
  const dzRange = container.querySelector(".ctrl-dz-range");
  const dzVal = container.querySelector(".ctrl-dz-val");

  const updateDeadzone = (nextVal) => {
    const clamped = Math.max(0, Math.min(0.5, Math.round(nextVal * 20) / 20));
    stateObj.profile.deadzone = clamped;
    dzRange.value = clamped.toFixed(2);
    dzVal.textContent = clamped.toFixed(2);
    onChange();
  };

  container.querySelector(".ctrl-apply-preset").addEventListener("click", async () => {
    const presetId = presetSel.value;
    stateObj.profile = await resolvePresetProfile(gameId, presetId);
    renderControllerEditor(container, stateObj, { onChange, gameId });
    onChange();
    toast(`Applied preset: ${stateObj.profile.name}`);
  });

  container.querySelector(".ctrl-reset-btn").addEventListener("click", () => {
    stateObj.profile = createDefaultControllerProfile(gameId);
    renderControllerEditor(container, stateObj, { onChange, gameId });
    onChange();
  });

  container.querySelector(".ctrl-dz-dec").addEventListener("click", () => {
    updateDeadzone((stateObj.profile.deadzone || 0) - 0.05);
  });
  container.querySelector(".ctrl-dz-inc").addEventListener("click", () => {
    updateDeadzone((stateObj.profile.deadzone || 0) + 0.05);
  });
  dzRange.addEventListener("input", () => {
    updateDeadzone(parseFloat(dzRange.value));
  });

  container.querySelector(".ctrl-inv-ly").addEventListener("change", (e) => {
    stateObj.profile.invert_left_y = e.target.checked;
    onChange();
  });
  container.querySelector(".ctrl-inv-ry").addEventListener("change", (e) => {
    stateObj.profile.invert_right_y = e.target.checked;
    onChange();
  });

  container.querySelectorAll(".ctrl-map-select").forEach((sel) => {
    sel.addEventListener("change", () => {
      const phys = sel.dataset.phys;
      const virt = sel.value;
      if (virt === phys) {
        delete stateObj.profile.remap[phys];
      } else {
        stateObj.profile.remap[phys] = virt;
      }
      stateObj.profile.name = isIdentityControllerProfile(stateObj.profile) ? "Default" : "Custom";
      const row = sel.closest(".ctrl-row");
      if (row) row.classList.toggle("remapped", virt !== phys);
      onChange();
    });
  });

  container.querySelectorAll(".ctrl-turbo-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const phys = btn.dataset.phys;
      const idx = stateObj.profile.turbo.indexOf(phys);
      if (idx >= 0) {
        stateObj.profile.turbo.splice(idx, 1);
        btn.setAttribute("aria-pressed", "false");
      } else {
        stateObj.profile.turbo.push(phys);
        btn.setAttribute("aria-pressed", "true");
      }
      onChange();
    });
  });
}

function updateGlobalCtrlSummary() {
  const badge = document.getElementById("global-ctrl-summary");
  if (!badge) return;
  const text = summarizeControllerProfile(globalCtrlState.profile);
  badge.textContent = text;
  badge.classList.toggle("active", text !== "Standard");
}

function updatePerGameCtrlSummary() {
  const modeSel = document.getElementById("settings-ctrl-mode");
  const badge = document.getElementById("settings-ctrl-summary");
  const hint = document.getElementById("settings-ctrl-global-hint");
  const editor = document.getElementById("settings-ctrl-editor");
  if (!modeSel || !badge || !editor) return;
  const globalText = summarizeControllerProfile(globalDefaultControllerProfile);
  if (hint) hint.textContent = `Global default: ${globalText}`;
  if (modeSel.value === "custom") {
    editor.hidden = false;
    const text = summarizeControllerProfile(perGameCtrlState.profile);
    badge.textContent = `Custom: ${text}`;
    badge.classList.add("active");
  } else {
    editor.hidden = true;
    badge.textContent = `Inherits global (${globalText})`;
    badge.classList.toggle("active", globalText !== "Standard");
  }
}

function renderGlobalControllerEditor() {
  const container = document.getElementById("global-ctrl-editor");
  if (!container) return;
  renderControllerEditor(container, globalCtrlState, {
    onChange: updateGlobalCtrlSummary,
    gameId: "default",
  });
  updateGlobalCtrlSummary();
}

function refreshControllerEditorLabels() {
  if (document.getElementById("global-ctrl-editor")?.children.length) {
    renderGlobalControllerEditor();
  }
  const gs = document.getElementById("game-settings");
  const modeSel = document.getElementById("settings-ctrl-mode");
  if (gs && !gs.hidden && modeSel && modeSel.value === "custom") {
    renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
      onChange: updatePerGameCtrlSummary,
      gameId: perGameCtrlState.gameId,
    });
  }
}

document.getElementById("settings-ctrl-mode")?.addEventListener("change", () => {
  const modeSel = document.getElementById("settings-ctrl-mode");
  if (modeSel.value === "custom") {
    renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
      onChange: updatePerGameCtrlSummary,
      gameId: perGameCtrlState.gameId,
    });
  }
  updatePerGameCtrlSummary();
});

document.getElementById("global-ctrl-save")?.addEventListener("click", async () => {
  const clean = normalizeControllerProfile(globalCtrlState.profile, "default");
  const payload = isIdentityControllerProfile(clean) ? null : clean;
  globalDefaultControllerProfile = payload;
  if (payload) {
    localStorage.setItem("omniplay-default-controller-profile", JSON.stringify(payload));
  } else {
    localStorage.removeItem("omniplay-default-controller-profile");
  }
  if (invoke) {
    try {
      const saved = await invoke("save_default_controller_profile", { profile: payload });
      globalDefaultControllerProfile = saved ? normalizeControllerProfile(saved, "default") : null;
      if (rustConfig) rustConfig.default_controller_profile = globalDefaultControllerProfile;
      toast(
        globalDefaultControllerProfile
          ? `Global controller profile saved (${summarizeControllerProfile(globalDefaultControllerProfile)}).`
          : "Global controller profile reset to Standard."
      );
    } catch (e) {
      toast(`Could not save global controller profile: ${e}`);
      return;
    }
  } else {
    toast("Global controller profile saved.");
  }
  updateGlobalCtrlSummary();
});

document.getElementById("global-ctrl-reset")?.addEventListener("click", async () => {
  globalCtrlState.profile = createDefaultControllerProfile("default");
  globalDefaultControllerProfile = null;
  localStorage.removeItem("omniplay-default-controller-profile");
  if (invoke) {
    try {
      await invoke("save_default_controller_profile", { profile: null });
      if (rustConfig) rustConfig.default_controller_profile = null;
    } catch (e) {
      toast(`Could not reset global controller profile: ${e}`);
      return;
    }
  }
  renderGlobalControllerEditor();
  toast("Global controller profile reset to Standard.");
});


bindSetting("set-merge-dupes", "mergeDupes", undefined, () => render());
bindSetting("set-glyphs", "glyphs", undefined, () => applyControllerGlyphs());
bindSetting("set-ui-sounds", "uiSounds");

// ---- Native File / Folder / Image Pickers & Drag-and-Drop -----------

document.getElementById("manual-browse").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: native file picker opens in the installed app.");
    return;
  }
  try {
    const picked = await invoke("pick_executable");
    if (!picked) return;
    document.getElementById("manual-executable").value = picked.path;
    const titleInput = document.getElementById("manual-title");
    if (!titleInput.value.trim()) titleInput.value = picked.suggested_title;
    document.getElementById("manual-profile").value = picked.suggested_profile;
    toast(`Selected ${picked.suggested_title}`);
  } catch (e) {
    toast(`Could not open file picker: ${e}`);
  }
});

document.getElementById("manual-import-shortcuts").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: shortcut import runs in the installed app.");
    return;
  }
  try {
    toast(await invoke("import_os_shortcuts"));
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

async function browseFolderInto(inputId, title) {
  if (!invoke) {
    toast("Demo mode: native folder picker opens in the installed app.");
    return;
  }
  try {
    const folder = await invoke("pick_folder", { title });
    if (folder) document.getElementById(inputId).value = folder;
  } catch (e) {
    toast(`Could not pick folder: ${e}`);
  }
}

document.getElementById("set-scan-browse").addEventListener("click", () =>
  browseFolderInto("set-scan-folder", "Choose extra games folder")
);
document.getElementById("set-download-browse").addEventListener("click", () =>
  browseFolderInto("set-download-dir", "Choose game install folder")
);
document.getElementById("rom-folder-browse").addEventListener("click", () =>
  browseFolderInto("rom-folder-input", "Choose ROMs folder")
);
document.getElementById("savesync-dest-browse").addEventListener("click", () =>
  browseFolderInto("savesync-dest", "Choose Save Sync destination folder")
);
document.getElementById("savesync-src-browse").addEventListener("click", () =>
  browseFolderInto("savesync-src", "Choose game save folder to back up")
);

// Drag & Drop an executable onto OmniPlay to pre-fill Add Game
window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", (e) => {
  e.preventDefault();
  const file = e.dataTransfer?.files?.[0];
  if (!file) return;
  openStores(true);
  const name = file.name.replace(/\.[^.]+$/, "").replace(/[_-]+/g, " ");
  document.getElementById("manual-title").value = name;
  if (file.path) document.getElementById("manual-executable").value = file.path;
  toast(`Dropped "${name}" — check the path and click Add game.`);
});

// ---- Real Artwork Search & Custom Image Import ----------------------

document.getElementById("art-search-btn").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  const box = document.getElementById("art-candidates");
  if (!invoke) {
    toast("Demo mode: artwork search fetches real covers in the installed app.");
    return;
  }
  box.hidden = false;
  box.innerHTML = `<span class="setting-hint">Searching real covers for "${escapeHtml(currentSettingsGame.title)}"…</span>`;
  try {
    const items = await invoke("search_artwork", { title: currentSettingsGame.title });
    if (!items.length) {
      box.innerHTML = `<span class="setting-hint">No artwork found — try Import image…</span>`;
      return;
    }
    box.innerHTML = items
      .map(
        (c, i) => `
      <button type="button" class="art-cand" data-art-idx="${i}">
        <img src="${escapeHtml(c.banner || c.cover || c.hero || "")}" alt="">
        <span>${escapeHtml(c.label)}</span>
      </button>`
      )
      .join("");
    box.querySelectorAll(".art-cand").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const picked = items[Number(btn.dataset.artIdx)];
        try {
          toast(
            await invoke("set_game_artwork", {
              id: currentSettingsGame.id,
              cover: picked.cover,
              banner: picked.banner,
              hero: picked.hero,
            })
          );
          box.hidden = true;
          await loadLibrary(false);
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch (e) {
    box.innerHTML = `<span class="setting-hint">${escapeHtml(String(e))}</span>`;
  }
});

document.getElementById("art-browse-btn").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  if (!invoke) {
    toast("Demo mode: local image import works in the installed app.");
    return;
  }
  try {
    const path = await invoke("pick_image");
    if (!path) return;
    toast(await invoke("import_local_artwork", { id: currentSettingsGame.id, path }));
    await loadLibrary(false);
  } catch (e) {
    toast(`Could not import image: ${e}`);
  }
});

// ---- Quick Console Slide-Over Drawer, Gaming Mode & Big Picture -----

let gamingModeActive = false;

function syncBigPictureButton() {
  const btn = document.getElementById("bigpicture-toggle");
  if (btn) {
    btn.innerHTML = settings.bigPicture
      ? `🖥️ <span>${escapeHtml(t("nav_desktop"))}</span>`
      : `🎮 <span>${escapeHtml(t("nav_bigpicture"))}</span>`;
  }
  const dFull = document.getElementById("dock-fullscreen");
  const dDesk = document.getElementById("dock-desktop");
  if (dFull) dFull.classList.toggle("active", !!settings.bigPicture);
  if (dDesk) dDesk.classList.toggle("active", !settings.bigPicture);
}

function toggleBigPicture(force) {
  const next = typeof force === "boolean" ? force : !settings.bigPicture;
  settings.bigPicture = next;
  saveSettings();
  document.body.classList.toggle("big-picture", next);
  syncBigPictureButton();
  if (invoke) {
    invoke("window_set_fullscreen", { fullscreen: next }).catch(() => {});
  }
  playUiSound("select");
}

document.getElementById("bigpicture-toggle").addEventListener("click", () => toggleBigPicture());
document.getElementById("guide-bigpicture").addEventListener("click", () => toggleBigPicture(true));
const dockFullBtn = document.getElementById("dock-fullscreen");
const dockDeskBtn = document.getElementById("dock-desktop");
if (dockFullBtn) dockFullBtn.addEventListener("click", () => toggleBigPicture(true));
if (dockDeskBtn) dockDeskBtn.addEventListener("click", () => toggleBigPicture(false));
document.getElementById("quick-bigpicture").addEventListener("click", () => {
  document.getElementById("quick-panel").hidden = true;
  toggleBigPicture();
});

function updateGamingPill(active) {
  gamingModeActive = !!active;
  const pill = document.getElementById("gaming-pill");
  if (pill) {
    pill.classList.toggle("on", gamingModeActive);
    pill.textContent = gamingModeActive ? `⚡ ${t("nav_gaming")} ON` : `⚡ ${t("nav_gaming")}`;
  }
  const st = document.getElementById("tele-gm-state");
  const btn = document.getElementById("quick-gm-toggle");
  if (st) st.textContent = gamingModeActive ? "ACTIVE" : "OFF";
  if (btn) btn.textContent = gamingModeActive ? t("gm_disable") : t("gm_enable");
}

async function openQuickPanel() {
  const drawer = document.getElementById("quick-panel");
  drawer.hidden = !drawer.hidden;
  if (!drawer.hidden) {
    await refreshQuickTelemetry();
    focusFirstControl(drawer);
  }
}

async function refreshQuickTelemetry() {
  const appsBox = document.getElementById("gm-detected-list");
  const selectedApps = new Set(
    (rustConfig?.gaming_mode?.background_apps_to_close || []).map((s) => s.toLowerCase())
  );
  if (!invoke) {
    document.getElementById("tele-ram").textContent = "7.4 / 16 GB";
    document.getElementById("tele-battery").textContent = "86% ⚡";
    document.getElementById("tele-disk").textContent = "240 GB";
    document.getElementById("tele-power").textContent = "Power profile: balanced";
    document.getElementById("tele-running").textContent = t("gm_no_game");
    appsBox.innerHTML = [
      { process_name: "chrome", label: "Google Chrome", ram_mb: 1240 },
      { process_name: "discord", label: "Discord", ram_mb: 340 },
    ]
      .map(
        (a) => `<label class="bg-app-row"><span><input type="checkbox" class="bg-app-chk" value="${escapeHtml(a.process_name)}"> ${escapeHtml(a.label)}</span><span class="ram">${a.ram_mb} MB</span></label>`
      )
      .join("");
    return;
  }
  try {
    const status = await invoke("gaming_mode_status");
    updateGamingPill(status.gaming_mode_active);
    document.getElementById("tele-ram").textContent =
      status.ram_used_gb != null && status.ram_total_gb != null
        ? `${status.ram_used_gb.toFixed(1)} / ${status.ram_total_gb.toFixed(0)} GB`
        : "—";
    document.getElementById("tele-battery").textContent =
      status.battery_percent != null
        ? `${status.battery_percent}%${status.battery_charging ? " ⚡" : ""}`
        : "AC";
    document.getElementById("tele-disk").textContent =
      status.free_disk_gb != null ? `${status.free_disk_gb.toFixed(0)} GB` : "—";
    let powerLine = `Power profile: ${status.power_profile || status.os}`;
    try {
      const rec = await invoke("handheld_recommendation", { travelMode: false, heavyGame: true });
      if (rec && rec.profile) {
        const tdp = rec.tdp_watts ? `, ${rec.tdp_watts}W TDP` : "";
        powerLine += ` · Suggested: ${rec.profile} (${rec.fps_cap} FPS${tdp})`;
      }
    } catch { /* ignore */ }
    document.getElementById("tele-power").textContent = powerLine;
    document.getElementById("tele-running").textContent = status.running_game
      ? `${t("gm_playing")} ${status.running_game}`
      : t("gm_no_game");
    const bgApps = status.background_apps || [];
    appsBox.innerHTML = bgApps.length
      ? bgApps
          .map(
            (a) => `
          <label class="bg-app-row">
            <span><input type="checkbox" class="bg-app-chk" value="${escapeHtml(a.process_name)}" ${selectedApps.has(a.process_name.toLowerCase()) ? "checked" : ""}> ${escapeHtml(a.label)}</span>
            <span class="ram">${a.ram_mb} MB</span>
          </label>`
          )
          .join("")
      : `<span class="setting-hint">${t("gm_no_apps")}</span>`;
    appsBox.querySelectorAll(".bg-app-chk").forEach((chk) => {
      chk.addEventListener("change", async () => {
        if (!rustConfig) return;
        const set = new Set(rustConfig.gaming_mode.background_apps_to_close || []);
        if (chk.checked) set.add(chk.value);
        else set.delete(chk.value);
        rustConfig.gaming_mode.background_apps_to_close = [...set];
        document.getElementById("gm-apps").value = rustConfig.gaming_mode.background_apps_to_close.join(", ");
        await syncRustConfig();
      });
    });
  } catch { /* ignore */ }
  if (rustConfig?.gaming_mode) {
    document.getElementById("gm-auto").checked = !!rustConfig.gaming_mode.auto_on_launch;
    document.getElementById("gm-power").checked = !!rustConfig.gaming_mode.high_performance_power;
    document.getElementById("gm-sleep").checked = !!rustConfig.gaming_mode.inhibit_sleep;
    document.getElementById("gm-apps").value = (rustConfig.gaming_mode.background_apps_to_close || []).join(", ");
  }
}

document.getElementById("guide-quick").addEventListener("click", openQuickPanel);
document.getElementById("gaming-pill").addEventListener("click", openQuickPanel);
document.getElementById("quick-close").addEventListener("click", () => {
  document.getElementById("quick-panel").hidden = true;
});

document.getElementById("quick-gm-toggle").addEventListener("click", async () => {
  const next = !gamingModeActive;
  if (!invoke) {
    updateGamingPill(next);
    toast(next ? "Demo mode: Gaming Mode ON." : "Demo mode: Gaming Mode OFF.");
    return;
  }
  try {
    toast(await invoke("gaming_mode_toggle", { enabled: next }));
    await refreshQuickTelemetry();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("gm-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) {
    toast("Gaming Mode rules saved.");
    return;
  }
  rustConfig.gaming_mode = {
    auto_on_launch: document.getElementById("gm-auto").checked,
    high_performance_power: document.getElementById("gm-power").checked,
    inhibit_sleep: document.getElementById("gm-sleep").checked,
    background_apps_to_close: document
      .getElementById("gm-apps")
      .value.split(",")
      .map((s) => s.trim())
      .filter(Boolean),
  };
  try {
    rustConfig = await invoke("save_config", { config: rustConfig });
    toast("Gaming Mode rules saved.");
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("quick-surprise").addEventListener("click", async () => {
  let pick = null;
  if (invoke) {
    try {
      pick = await invoke("pick_random_game", { minutesAvailable: 30 });
    } catch { /* fallback below */ }
  }
  if (!pick) {
    const pool = games.filter((g) => g.installed).length ? games.filter((g) => g.installed) : games;
    if (!pool.length) {
      toast(settings.language === "fr" ? "Connectez d'abord un store ou ajoutez un jeu." : "Connect a store or add a game first!");
      return;
    }
    pick = pool[Math.floor(Math.random() * pool.length)];
  }
  closeAllPanels();
  section = "all";
  filter = "all";
  searchText = "";
  const list = visibleGames();
  const idx = list.findIndex((g) => g.id === pick.id);
  focusIndex = idx >= 0 ? idx : 0;
  render();
  toast(settings.language === "fr" ? `🎲 Jeu au hasard : ${pick.title} !` : `🎲 Surprise pick: ${pick.title}!`);
});

// ---- Console Hub (Emulators, Storage, Save Sync, Streaming) ---------

async function openToolsPanel(tab = "emulators") {
  showOnlyPanel("tools-panel", "guide-tools");
  switchHubTab(tab);
  if (rustConfig) {
    document.getElementById("savesync-dest").value = rustConfig.save_sync_dir || "";
    document.getElementById("stream-host").value = rustConfig.moonlight_host || "";
    document.getElementById("stream-mac").value = rustConfig.moonlight_mac || "";
    renderRomFolders();
  }
  await refreshStorageReport();
  await refreshEmulators();
}

function switchHubTab(tab) {
  document.querySelectorAll(".hub-tabs button").forEach((b) => b.classList.toggle("active", b.dataset.hub === tab));
  document.querySelectorAll(".hub-page").forEach((p) => { p.hidden = p.dataset.hubPage !== tab; });
}

document.getElementById("guide-tools").addEventListener("click", () => openToolsPanel("emulators"));
document.getElementById("tools-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.querySelectorAll(".hub-tabs button").forEach((btn) => {
  btn.addEventListener("click", () => {
    switchHubTab(btn.dataset.hub);
    if (btn.dataset.hub === "storage") refreshStorageReport();
    if (btn.dataset.hub === "emulators") refreshEmulators();
    if (btn.dataset.hub === "recomp") refreshRecomp();
  });
});

function renderRomFolders() {
  const ul = document.getElementById("rom-folders-list");
  const folders = rustConfig?.rom_folders || [];
  ul.innerHTML = folders
    .map(
      (f, i) =>
        `<li><span>${escapeHtml(f)}</span><button type="button" class="btn-ghost" data-rm-rom="${i}">Remove</button></li>`
    )
    .join("");
  ul.querySelectorAll("[data-rm-rom]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      rustConfig.rom_folders.splice(Number(btn.dataset.rmRom), 1);
      await syncRustConfig();
      renderRomFolders();
      await refreshEmulators();
    });
  });
}

async function refreshEmulators() {
  const emuBox = document.getElementById("emu-detected");
  const box = document.getElementById("roms-results");
  if (!invoke) {
    emuBox.innerHTML = [
      ["Ryujinx (Switch 1)", "Switch"],
      ["Eden (Switch 1)", "Switch"],
      ["Dolphin (GameCube / Wii)", "GC / Wii"],
      ["PCSX2 (PS2)", "PS2"],
      ["RPCS3 (PS3)", "PS3"],
      ["RetroArch", "Multi"],
    ]
      .map(
        ([name, sys]) => `<div class="rom-card"><strong>${escapeHtml(name)}</strong><span>${escapeHtml(sys)}</span></div>`
      )
      .join("");
    box.innerHTML = `<span class="setting-hint">Add a ROM folder in the installed app to scan Switch (.nsp/.xci), SNES, PS1, PS2, GBA, GameCube &amp; more.</span>`;
    return;
  }
  try {
    const emus = await invoke("detect_emulators");
    const installed = emus.filter((e) => e.installed);
    const shown = installed.length ? installed : emus.slice(0, 12);
    emuBox.innerHTML = shown
      .map(
        (e) => `
      <div class="rom-card">
        <strong>${escapeHtml(e.name)}</strong>
        <span>${e.installed ? "✅ Detected" : "Not installed"}</span>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
  try {
    const roms = await invoke("scan_emulators");
    if (!roms.length) {
      box.innerHTML = `<span class="setting-hint">No ROMs found yet. Add one of your ROM folders above (supports Switch .nsp/.xci &amp; per-console subfolders).</span>`;
      return;
    }
    box.innerHTML = roms
      .slice(0, 60)
      .map(
        (r, i) => `
      <div class="rom-card">
        <strong>${escapeHtml(r.title)}</strong>
        <span>${escapeHtml(String(r.system).toUpperCase())}</span>
        <button type="button" class="play-button rom-play" data-rom-idx="${i}">▶ Play</button>
      </div>`
      )
      .join("");
    box.querySelectorAll(".rom-play").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const rom = roms[Number(btn.dataset.romIdx)];
        try {
          toast(await invoke("launch_rom", { path: rom.path, system: rom.system }));
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch (e) {
    box.innerHTML = `<span class="setting-hint">${escapeHtml(String(e))}</span>`;
  }
}

async function refreshRecomp() {
  const installedBox = document.getElementById("recomp-installed");
  const catBox = document.getElementById("recomp-catalog");
  if (!invoke) {
    installedBox.innerHTML = `<span class="setting-hint">Add or scan your static recompilations in the installed app.</span>`;
    catBox.innerHTML = [
      ["Majora's Mask: Recompiled", "N64 Recomp"],
      ["Star Fox 64: Recompiled", "N64 Recomp"],
      ["Mario Kart 64: Recompiled", "N64 Recomp"],
      ["Sonic Unleashed: Recompiled", "Xbox 360 Recomp"],
      ["Ship of Harkinian", "N64 Native"],
      ["OpenGOAL (Jak & Daxter)", "PS2 Recomp"],
    ]
      .map(([n, p]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(p)}</span></div>`)
      .join("");
    return;
  }
  try {
    const items = await invoke("list_recomp");
    installedBox.innerHTML = items.length
      ? items
          .map(
            (r) => `
        <div class="dl-item">
          <div class="dl-item-head">
            <div>
              <div class="dl-item-title">${escapeHtml(r.title)}</div>
              <div class="dl-item-sub">${escapeHtml(r.platform)} · ${escapeHtml(r.executable)}</div>
            </div>
            <div class="inline-actions">
              <button type="button" class="btn-primary recomp-play" data-recomp-id="${escapeHtml(r.id)}">▶ Play</button>
              <button type="button" class="btn-ghost recomp-rm" data-recomp-id="${escapeHtml(r.id)}">Remove</button>
            </div>
          </div>
        </div>`
          )
          .join("")
      : `<span class="setting-hint">No recompilations added yet. Click "Scan a folder for recomps…" or Browse for an executable above.</span>`;
    installedBox.querySelectorAll(".recomp-play").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("launch_game", { id: `manual:recomp:${btn.dataset.recompId}` }));
        } catch (e) {
          toast(String(e));
        }
      });
    });
    installedBox.querySelectorAll(".recomp-rm").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("remove_recomp", { id: btn.dataset.recompId }));
          await refreshRecomp();
          await loadLibrary(false);
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch { /* ignore */ }
  try {
    const catalog = await invoke("recomp_catalog");
    catBox.innerHTML = catalog
      .map(
        (p) => `
      <div class="rom-card">
        <strong>${escapeHtml(p.name)}</strong>
        <span>${escapeHtml(p.platform)}</span>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("recomp-browse").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const picked = await invoke("pick_executable");
    if (!picked) return;
    document.getElementById("recomp-exec").value = picked.path;
    const t = document.getElementById("recomp-title");
    if (!t.value.trim()) t.value = picked.suggested_title;
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("recomp-add").addEventListener("click", async () => {
  if (!invoke) return;
  const title = document.getElementById("recomp-title").value.trim();
  const platform = document.getElementById("recomp-platform").value;
  const executable = document.getElementById("recomp-exec").value.trim();
  try {
    toast(await invoke("add_recomp", { title, platform, executable }));
    document.getElementById("recomp-title").value = "";
    document.getElementById("recomp-exec").value = "";
    await refreshRecomp();
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("recomp-scan-btn").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const folder = await invoke("pick_folder", { title: "Choose folder containing Recomp builds" });
    if (!folder) return;
    toast(await invoke("scan_recomp_folder", { folder }));
    await refreshRecomp();
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("rom-folder-add").addEventListener("click", async () => {
  const input = document.getElementById("rom-folder-input");
  const folder = input.value.trim();
  if (!folder) return;
  if (rustConfig) {
    if (!rustConfig.rom_folders) rustConfig.rom_folders = [];
    if (!rustConfig.rom_folders.includes(folder)) rustConfig.rom_folders.push(folder);
    await syncRustConfig();
    renderRomFolders();
    await refreshEmulators();
  }
  input.value = "";
});

async function refreshStorageReport() {
  const list = document.getElementById("storage-list");
  if (!invoke) {
    document.getElementById("storage-summary").textContent = "Installed storage breakdown (demo)";
    document.getElementById("storage-orphans").textContent = "0 orphan Proton prefixes";
    list.innerHTML = "";
    return;
  }
  try {
    const rep = await invoke("storage_report");
    const free = rep.free_disk_gb != null ? ` · ${rep.free_disk_gb.toFixed(0)} GB free` : "";
    document.getElementById("storage-summary").textContent =
      `Installed games: ${formatBytes(rep.total_game_bytes) || "0 MB"}${free}`;
    document.getElementById("storage-orphans").textContent =
      `${rep.orphan_prefixes} orphan Proton prefix(es) (${formatBytes(rep.orphan_prefix_bytes) || "0 MB"})`;
    list.innerHTML = rep.games
      .slice(0, 25)
      .map(
        (g) => `
      <div class="dl-item">
        <div class="dl-item-head">
          <div>
            <div class="dl-item-title">${escapeHtml(g.title)}</div>
            <div class="dl-item-sub">${escapeHtml(STORE_LABELS[g.store] || g.store)} · ${formatBytes(g.bytes) || "Size unknown"}</div>
          </div>
        </div>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("storage-clean-btn").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    toast(await invoke("clean_orphan_prefixes"));
    await refreshStorageReport();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("savesync-dest-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) return;
  rustConfig.save_sync_dir = document.getElementById("savesync-dest").value.trim() || null;
  await syncRustConfig();
  toast("Save Sync destination saved.");
});

document.getElementById("savesync-backup-btn").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: Save Sync runs in the installed app.");
    return;
  }
  const sourceDir = document.getElementById("savesync-src").value.trim();
  const label = document.getElementById("savesync-label").value.trim() || "game";
  try {
    toast(await invoke("backup_saves", { sourceDir, label }));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("stream-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) return;
  rustConfig.moonlight_host = document.getElementById("stream-host").value.trim() || null;
  rustConfig.moonlight_mac = document.getElementById("stream-mac").value.trim() || null;
  await syncRustConfig();
  toast("Streaming host saved.");
});

document.getElementById("stream-wol").addEventListener("click", async () => {
  if (!invoke) return;
  const mac = document.getElementById("stream-mac").value.trim();
  try {
    toast(await invoke("wol_wake", { mac }));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("stream-launch").addEventListener("click", async () => {
  if (!invoke) return;
  const host = document.getElementById("stream-host").value.trim();
  try {
    toast(await invoke("launch_moonlight", { host }));
  } catch (e) {
    toast(String(e));
  }
});

let currentRunningGame = null;
let switcherIndex = 0;

if (listen) {
  listen("gaming-mode", (event) => {
    updateGamingPill(!!event.payload);
  });
  listen("game-started", (event) => {
    currentRunningGame = event.payload || null;
  });
  listen("game-exited", async (event) => {
    if (!currentRunningGame || !event.payload?.id || currentRunningGame.id === event.payload.id) {
      currentRunningGame = null;
    }
    const { id, title, minutes, error } = event.payload || {};
    if (error) {
      toastLaunchFailure(`${t("launch_failed")} ${title || "game"}: ${error}`, id);
    } else if (title) {
      toast(minutes > 0 ? `${title} ${t("game_closed")} (+${minutes}m)` : `${title} ${t("game_closed")}`);
    }
    await loadLibrary(false);
  });
}

const prevButtons = new Map();
let lastStickMove = 0;

function runMappedAction(action) {
  if (action === "play") { playUiSound("select"); playFocused(); }
  else if (action === "back") { playUiSound("back"); back(); }
  else if (action === "favorite") { playUiSound("move"); toggleFavorite(); }
  else if (action === "settings") { playUiSound("select"); openGameSettings(); }
}

function pollGamepad() {
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  const pad = [...pads].find(Boolean);
  const padStatus = document.getElementById("set-pad-status");
  if (pad) {
    if (padStatus) padStatus.textContent = `Connected: ${pad.id}`;
    const lower = (pad.id || "").toLowerCase();
    const nextKind =
      lower.includes("dualsense") || lower.includes("dualshock") || lower.includes("playstation") || lower.includes("054c")
        ? "playstation"
        : lower.includes("nintendo") || lower.includes("pro controller") || lower.includes("joy-con") || lower.includes("057e")
          ? "nintendo"
          : "xbox";
    if (nextKind !== detectedPadKind) {
      detectedPadKind = nextKind;
      applyControllerGlyphs();
    }
    const edge = (i) => {
      const pressed = !!pad.buttons[i]?.pressed;
      const was = prevButtons.get(i);
      prevButtons.set(i, pressed);
      return pressed && !was;
    };
    // Optional modules (quick search) can take over controller input.
    if (window.OmniPlayGamepadHook?.(pad, edge)) {
      checkHandheldOverlayCombo(pad);
      requestAnimationFrame(pollGamepad);
      return;
    }
    const oskEl = document.getElementById("osk-modal");
    const inOsk = !!(oskEl && !oskEl.hidden);
    const llm = document.getElementById("launch-log-modal");
    const inLaunchLog = !!(llm && !llm.hidden);
    const lb = document.getElementById("shot-lightbox");
    const inLightbox = !!(lb && !lb.hidden);
    const sw = document.getElementById("switcher-overlay");
    const inSwitcher = !!(sw && !sw.hidden);
    const activeBox = activeModalOrPanel();
    const inPanel = !!activeBox;

    if (inOsk) {
      if (edge(12)) { playUiSound("move"); moveOskFocus(0, -1); }
      if (edge(13)) { playUiSound("move"); moveOskFocus(0, 1); }
      if (edge(14)) { playUiSound("move"); moveOskFocus(-1, 0); }
      if (edge(15)) { playUiSound("move"); moveOskFocus(1, 0); }
      if (edge(0)) { playUiSound("select"); pressOskActiveKey(); }
      if (edge(1)) { playUiSound("back"); closeOsk(false); }
      if (edge(2)) { playUiSound("back"); oskBackspace(); }
      if (edge(3)) { playUiSound("move"); oskInsert(" "); }
      if (edge(4) || edge(5)) { playUiSound("move"); toggleOskSymbols(); }
      if (edge(9)) { playUiSound("select"); closeOsk(true); }
    } else if (inLaunchLog) {
      if (edge(12)) scrollLaunchLog(-1);
      if (edge(13)) scrollLaunchLog(1);
      if (edge(14)) { playUiSound("move"); movePanelFocus("ArrowLeft"); }
      if (edge(15)) { playUiSound("move"); movePanelFocus("ArrowRight"); }
      if (edge(4)) { playUiSound("move"); moveLaunchLogSession(-1); }
      if (edge(5)) { playUiSound("move"); moveLaunchLogSession(1); }
      if (edge(0)) {
        if (llm.contains(document.activeElement) && document.activeElement.tagName === "BUTTON") {
          playUiSound("select");
          document.activeElement.click();
        }
      }
      if (edge(1)) { playUiSound("back"); closeLaunchLog(); }
    } else if (inLightbox) {
      if (edge(14) || edge(4)) { playUiSound("move"); moveShotLightbox(-1); }
      if (edge(15) || edge(5)) { playUiSound("move"); moveShotLightbox(1); }
      if (edge(1)) { playUiSound("back"); closeShotLightbox(); }
    } else if (inSwitcher) {
      if (edge(14) || edge(4)) { playUiSound("move"); moveSwitcher(-1); }
      if (edge(15) || edge(5)) { playUiSound("move"); moveSwitcher(1); }
      if (edge(0)) { playUiSound("select"); activateSwitcherCard(); }
      if (edge(1)) { playUiSound("back"); sw.hidden = true; }
      if (edge(2)) { playUiSound("back"); closeRunningFromSwitcher(); }
    } else {
      if (edge(12)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowUp") : move(0, -1); }
      if (edge(13)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowDown") : move(0, 1); }
      if (edge(14)) {
        playUiSound("move");
        if (inPanel && !adjustFocusedRange(-1)) movePanelFocus("ArrowLeft");
        else if (!inPanel) move(-1, 0);
      }
      if (edge(15)) {
        playUiSound("move");
        if (inPanel && !adjustFocusedRange(1)) movePanelFocus("ArrowRight");
        else if (!inPanel) move(1, 0);
      }
      if (edge(0)) {
        if (inPanel) {
          const el = activeBox.contains(document.activeElement)
            ? document.activeElement
            : panelControls()[0];
          if (el) {
            if (document.activeElement !== el) el.focus();
            if (el.tagName === "SELECT" && el.options.length > 0) {
              el.selectedIndex = (el.selectedIndex + 1) % el.options.length;
              el.dispatchEvent(new Event("change", { bubbles: true }));
            } else {
              el.click();
            }
          }
        } else {
          runMappedAction(settings.mapping.a);
        }
      }
      if (edge(1)) runMappedAction(settings.mapping.b);
      if (edge(2)) {
        if (inPanel) {
          const el = document.activeElement;
          if (el && activeBox.contains(el) && el.tagName === "SELECT" && el.options.length > 0) {
            el.selectedIndex = (el.selectedIndex - 1 + el.options.length) % el.options.length;
            el.dispatchEvent(new Event("change", { bubbles: true }));
          }
        } else {
          runMappedAction(settings.mapping.x);
        }
      }
      if (!inPanel && edge(3)) runMappedAction(settings.mapping.y);
      const lb = edge(4);
      const rb = edge(5);
      if (!inPanel && (lb || rb)) {
        const order = ["recent", "all", "installed", "favorites", "unplayed"];
        const idx = order.indexOf(section);
        const next = (idx + (rb ? 1 : -1) + order.length) % order.length;
        section = order[next];
        focusRow = 0;
        focusIndex = 0;
        closeAllPanels();
        playUiSound("move");
        render();
      }
    }
    checkHandheldOverlayCombo(pad);

    const now = performance.now();
    const dz = settings.deadzone || 0.5;
    if (now - lastStickMove > 180) {
      const ax = pad.axes[0] || 0;
      const ay = pad.axes[1] || 0;
      if (Math.abs(ax) > dz) {
        playUiSound("move");
        if (inOsk) moveOskFocus(ax > 0 ? 1 : -1, 0);
        else if (inSwitcher) moveSwitcher(ax > 0 ? 1 : -1);
        else if (inLaunchLog) movePanelFocus(ax > 0 ? "ArrowRight" : "ArrowLeft");
        else if (inPanel) movePanelFocus(ax > 0 ? "ArrowRight" : "ArrowLeft");
        else move(ax > 0 ? 1 : -1, 0);
        lastStickMove = now;
      } else if (Math.abs(ay) > dz) {
        playUiSound("move");
        if (inOsk) {
          moveOskFocus(0, ay > 0 ? 1 : -1);
        } else if (inLaunchLog) {
          scrollLaunchLog(ay > 0 ? 1 : -1);
        } else if (!inSwitcher) {
          inPanel ? movePanelFocus(ay > 0 ? "ArrowDown" : "ArrowUp") : move(0, ay > 0 ? 1 : -1);
        }
        lastStickMove = now;
      }
    }
  }
  requestAnimationFrame(pollGamepad);
}

// ---- Xbox Cloud Gaming, Weekly Free Games, App Switcher & Power -----

const CLOUD_QUICK_TITLES = [
  ["Fortnite (Free — no Game Pass needed)", "https://www.xbox.com/play/games/fortnite/BT5P2X999VH2"],
  ["Forza Horizon 5", "https://www.xbox.com/play/games/forza-horizon-5/9NNX1VBB6R18"],
  ["Sea of Thieves", "https://www.xbox.com/play/games/sea-of-thieves-2024-edition/9P2N57MC619K"],
  ["Halo Infinite", "https://www.xbox.com/play/games/halo-infinite-campaign/9NP1P1WFS0LB"],
  ["Starfield", "https://www.xbox.com/play/games/starfield/9NCJSXWZTP88"],
  ["Browse full Xbox Cloud catalog", "https://www.xbox.com/play"],
];

async function launchXboxCloud(url = "https://www.xbox.com/play") {
  if (!invoke) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  try {
    toast(await invoke("launch_xbox_cloud", { url }));
  } catch (e) {
    toast(String(e), true);
  }
}

async function openCloudPanel() {
  showOnlyPanel("cloud-panel", "guide-cloud");
  const grid = document.getElementById("cloud-quick-grid");
  grid.innerHTML = CLOUD_QUICK_TITLES.map(
    ([title, url]) => `
      <div class="rom-card">
        <strong>${escapeHtml(title)}</strong>
        <span>Xbox Cloud Gaming</span>
        <button type="button" class="play-button cloud-item-btn" data-url="${escapeHtml(url)}">${t("btn_play")}</button>
      </div>`
  ).join("");
  grid.querySelectorAll(".cloud-item-btn").forEach((btn) => {
    btn.addEventListener("click", () => launchXboxCloud(btn.dataset.url));
  });

  const ecoBox = document.getElementById("cloud-eco-status");
  if (!invoke) {
    ecoBox.innerHTML = [
      ["Xodus (PC Game Pass on Linux)", "Not installed"],
      ["OpenXCloud (Native WebRTC)", "Not installed"],
      ["Greenlight (Xbox Cloud / Remote)", "Not installed"],
    ]
      .map(([n, s]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(s)}</span></div>`)
      .join("");
    return;
  }
  try {
    const eco = await invoke("detect_xbox_ecosystem");
    ecoBox.innerHTML = [
      ["Xodus (PC Game Pass / GDK on Linux)", eco.xodus_installed ? "✅ Detected" : "Not installed"],
      ["OpenXCloud (Native WebRTC)", eco.openxcloud_installed ? "✅ Detected" : "Not installed"],
      ["Greenlight (xCloud / Remote Play)", eco.greenlight_installed ? "✅ Detected" : "Not installed"],
    ]
      .map(([n, s]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(s)}</span></div>`)
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("guide-cloud")?.addEventListener("click", openCloudPanel);
document.getElementById("cloud-close")?.addEventListener("click", () => { closeAllPanels(); render(); });
const cloudStoreChip = document.querySelector(".cloud-hero-banner .hero-chip");
if (cloudStoreChip) {
  cloudStoreChip.insertAdjacentHTML("afterbegin", storeLogoSvg("xbox-cloud", true));
}
document.getElementById("cloud-launch-home")?.addEventListener("click", () => launchXboxCloud("https://www.xbox.com/play"));

async function openFreeGamesPanel() {
  showOnlyPanel("free-panel", "guide-free");
  const list = document.getElementById("free-list");
  if (!invoke) {
    list.innerHTML = `<p class="setting-hint">Live Epic Games Store weekly freebies load in the installed app.</p>`;
    return;
  }
  list.innerHTML = `<p class="setting-hint">Checking Epic Games Store weekly free games…</p>`;
  try {
    const offers = await invoke("fetch_free_games");
    if (!offers.length) {
      list.innerHTML = `<p class="setting-hint">No free game offers returned right now.</p>`;
      return;
    }
    list.innerHTML = offers
      .map(
        (o) => `
      <article class="free-card">
        ${safeArtUrl(o.image) ? `<img src="${escapeHtml(safeArtUrl(o.image))}" alt="" loading="lazy">` : ""}
        <div class="free-card-body">
          <span class="hero-pill">${storeLogoSvg(o.store, true)}<span>${o.active_now ? "FREE NOW" : "UPCOMING"} · ${escapeHtml(o.store)}</span></span>
          <h4>${escapeHtml(o.title)}</h4>
          <div class="free-card-foot">
            <span class="setting-hint">${o.end_date ? escapeHtml(o.end_date) : ""}</span>
            <button type="button" class="btn-primary free-claim-btn" data-url="${escapeHtml(o.url)}">Claim</button>
          </div>
        </div>
      </article>`
      )
      .join("");
    list.querySelectorAll(".free-claim-btn").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("open_external_url", { url: btn.dataset.url }));
        } catch (e) {
          toast(String(e), true);
        }
      });
    });
  } catch (e) {
    list.innerHTML = `<p class="setting-hint">${escapeHtml(String(e))}</p>`;
  }
}

document.getElementById("guide-free")?.addEventListener("click", openFreeGamesPanel);
document.getElementById("free-refresh")?.addEventListener("click", openFreeGamesPanel);
document.getElementById("free-prime-link")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    toast(await invoke("open_external_url", { url: "https://gaming.amazon.com/home" }));
  } catch (e) {
    toast(String(e), true);
  }
});
document.getElementById("free-close")?.addEventListener("click", () => { closeAllPanels(); render(); });

function syncSwitcherActive() {
  const cards = [...document.querySelectorAll("#switcher-strip .switcher-card")];
  if (!cards.length) return;
  switcherIndex = Math.max(0, Math.min(switcherIndex, cards.length - 1));
  cards.forEach((c, i) => c.classList.toggle("active", i === switcherIndex));
  cards[switcherIndex].focus();
  cards[switcherIndex].scrollIntoView({ behavior: "smooth", inline: "center", block: "nearest" });
}

function moveSwitcher(delta) {
  const cards = document.querySelectorAll("#switcher-strip .switcher-card");
  if (!cards.length) return;
  switcherIndex = (switcherIndex + delta + cards.length) % cards.length;
  syncSwitcherActive();
}

function activateSwitcherCard() {
  const cards = [...document.querySelectorAll("#switcher-strip .switcher-card")];
  const card = cards[switcherIndex];
  if (!card) return;
  const overlay = document.getElementById("switcher-overlay");
  if (card.dataset.swRunning === "1") {
    overlay.hidden = true;
    toast(`Resuming ${currentRunningGame?.title || "game"}…`);
    return;
  }
  const id = card.dataset.swId;
  overlay.hidden = true;
  const selected = games.find((g) => g.id === id);
  if (windowsOnlyGame(selected)) {
    playWindowsOnlyGame(selected);
    return;
  }
  closeAllPanels();
  section = "all";
  filter = "all";
  searchText = "";
  const list = visibleGames();
  const idx = list.findIndex((g) => g.id === id);
  if (idx >= 0) focusIndex = idx;
  render();
  playFocused();
}

async function closeRunningFromSwitcher() {
  if (!currentRunningGame) return;
  if (!invoke) {
    toast("Demo mode: closing a running game runs in the installed app.");
    return;
  }
  try {
    toast(await invoke("stop_running_game"));
    currentRunningGame = null;
    await openAppSwitcher();
  } catch (e) {
    toast(String(e), true);
  }
}

async function openAppSwitcher() {
  const overlay = document.getElementById("switcher-overlay");
  const strip = document.getElementById("switcher-strip");
  if (!overlay || !strip) return;
  if (invoke) {
    try {
      currentRunningGame = await invoke("get_running_game");
    } catch { /* ignore */ }
  }
  const pool = [...games]
    .filter((g) => g.installed || recent.includes(g.id))
    .sort((a, b) => (b.last_played || 0) - (a.last_played || 0))
    .slice(0, 8);
  let items = pool.length ? pool : games.slice(0, 6);
  if (currentRunningGame) {
    const runningEntry = games.find((g) => g.id === currentRunningGame.id) || {
      id: currentRunningGame.id,
      title: currentRunningGame.title,
      store: "manual",
      installed: true,
    };
    items = [runningEntry, ...items.filter((g) => g.id !== runningEntry.id)].slice(0, 8);
  }
  switcherIndex = 0;
  strip.innerHTML = items
    .map((g, i) => {
      const isRunning = !!(currentRunningGame && g.id === currentRunningGame.id);
      const art = gameArt(g, "hero");
      return `
      <article class="switcher-card ${i === 0 ? "active" : ""} ${isRunning ? "running" : ""}" data-sw-id="${escapeHtml(g.id)}" data-sw-running="${isRunning ? "1" : "0"}" tabindex="0">
        <div class="switcher-card-head">
          <span>${escapeHtml(g.title)}</span>
          ${isRunning
            ? `<span class="switcher-running-pill">RUNNING NOW</span>`
            : `<span class="hero-pill">${storeLogoSvg(g.store, true)}${escapeHtml(STORE_LABELS[g.store] || g.store)}</span>`}
        </div>
        ${art ? `<img src="${escapeHtml(art)}" alt="">` : ""}
        <div class="switcher-card-foot">
          <span><kbd class="xb xb-a">A</kbd> ${isRunning ? "Resume" : escapeHtml(t("foot_play"))}</span>
          <div class="switcher-card-actions">
            ${isRunning ? `<button type="button" class="btn-danger sw-close-btn">Close Game</button>` : ""}
            <button type="button" class="btn-primary sw-play-btn" data-sw-id="${escapeHtml(g.id)}" data-sw-running="${isRunning ? "1" : "0"}">${isRunning ? "Resume" : t("btn_play")}</button>
          </div>
        </div>
      </article>`;
    })
    .join("");
  strip.querySelectorAll(".switcher-card").forEach((card) => {
    const g = games.find((game) => game.id === card.dataset.swId);
    if (!windowsOnlyGame(g) || card.dataset.swRunning === "1") return;
    card.classList.add("card-windows-only");
    card.title = windowsOnlyLabel(g);
    const button = card.querySelector(".sw-play-btn");
    if (button) applyPlatformAction(button, g);
    const hint = card.querySelector(".switcher-card-foot > span");
    if (hint) {
      while (hint.lastChild && hint.lastChild.nodeType !== 3 && hint.childNodes.length > 1) hint.removeChild(hint.lastChild);
      hint.replaceChildren(hint.querySelector("kbd"), document.createTextNode(" " + windowsOnlyLabel(g)));
    }
  });
  strip.querySelectorAll(".sw-close-btn").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      closeRunningFromSwitcher();
    });
  });
  strip.querySelectorAll(".sw-play-btn, .switcher-card").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      const card = el.closest(".switcher-card");
      const cards = [...strip.querySelectorAll(".switcher-card")];
      switcherIndex = Math.max(0, cards.indexOf(card));
      if (el.classList.contains("sw-play-btn")) {
        activateSwitcherCard();
      } else {
        syncSwitcherActive();
      }
    });
  });
  overlay.hidden = false;
  requestAnimationFrame(() => syncSwitcherActive());
}

document.getElementById("switcher-close")?.addEventListener("click", () => {
  document.getElementById("switcher-overlay").hidden = true;
});

for (const [btnId, action] of [
  ["power-sleep", "sleep"],
  ["power-restart", "restart"],
  ["power-shutdown", "shutdown"],
]) {
  document.getElementById(btnId)?.addEventListener("click", async () => {
    closeQuitDialog();
    if (!invoke) {
      toast(`Demo mode: power action "${action}" runs in the installed app.`);
      return;
    }
    try {
      toast(await invoke("system_power_action", { action }));
    } catch (e) {
      toast(String(e), true);
    }
  });
}

// ---- Clock & Boot ---------------------------------------------------

function tickClock() {
  const now = new Date();
  document.getElementById("clock").textContent = now.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

function dismissFirstRun() {
  // The setup wizard (wizard.js) handles Back itself: previous step, or close.
  if (window.OmniPlayWizard?.isOpen() && window.OmniPlayWizard.handleBack()) return;
  document.getElementById("firstrun").hidden = true;
  localStorage.setItem("omniplay-welcomed", "1");
  window.scrollTo({ top: 0, behavior: "instant" });
}

document.getElementById("firstrun-skip").addEventListener("click", dismissFirstRun);
document.getElementById("firstrun-connect").addEventListener("click", () => {
  dismissFirstRun();
  openStores(false);
});

applySettings();
applyControllerGlyphs();
applyTextScale();

// First launch welcome
if (!localStorage.getItem("omniplay-welcomed")) {
  document.getElementById("firstrun").hidden = false;
}

renderScanFolders();
tickClock();
setInterval(tickClock, 15000);
const fastColdEl = document.getElementById("set-fast-cold-start");
if (fastColdEl) {
  fastColdEl.checked = settings.fastColdStart !== false;
  fastColdEl.addEventListener("change", (e) => {
    settings.fastColdStart = e.target.checked;
    saveSettings();
    if (!settings.fastColdStart) {
      try { localStorage.removeItem(LIBRARY_CACHE_KEY); } catch {}
    }
  });
}

// Fast cold start: render cached library immediately before scanning disk/stores
const cachedSnap = readCachedLibrary();
if (cachedSnap) {
  games = cachedSnap.games;
  render();
  dismissColdSplash();
}

// Apply --big-picture boot CLI flag and detect handheld hardware
if (invoke) {
  invoke("get_boot_flags")
    .then((flags) => {
      if (flags?.big_picture && !flags?.windowed && !settings.bigPicture) {
        toggleBigPicture(true);
      }
    })
    .catch(() => {});
  invoke("detect_handheld_device")
    .then((profile) => {
      detectedHandheldProfile = profile;
      const hint = document.getElementById("set-handheld-detected");
      if (hint && profile) {
        const extra = profile.screen_hint ? ` (${profile.screen_hint})` : "";
        hint.textContent = `Detected device: ${profile.display_name}${extra}`;
      }
    })
    .catch(() => {});
} else {
  const hint = document.getElementById("set-handheld-detected");
  if (hint) hint.textContent = "Detected device: Browser preview";
}

refreshSettingsDynamic();
refreshAutostart();
loadLibrary(false);
// Defer non-critical network calls so cold start hits interactive Big Picture first
setTimeout(() => {
  if (updateAuto.checked) checkForUpdates(false);
}, 2200);
requestAnimationFrame(pollGamepad);

// ---- Compatibility tool manager (Linux) -----------------------------


function runnerOptionsHtml(fallback) {
  if (!runnerInventory || !runnerInventory.supported || !runnerInventory.runners.length) return fallback;
  return runnerInventory.runners
    .map((r) => '<option value="' + escapeHtml(r.id) + '">' + escapeHtml(r.name) + "</option>")
    .join("");
}

function setLinuxOnlyVisible(visible) {
  document.querySelectorAll("[data-linux-only]").forEach((el) => {
    if (!el.classList.contains("settings-page")) el.hidden = !visible;
    else if (!visible) el.hidden = true;
    el.dataset.unsupported = visible ? "" : "1";
  });
  const tab = document.querySelector('#settings-nav button[data-cat="proton"]');
  if (tab) tab.hidden = !visible;
}

async function refreshRunnerManager() {
  if (!invoke) {
    setLinuxOnlyVisible(false);
    return;
  }
  try {
    runnerInventory = await invoke("runner_inventory");
  } catch {
    runnerInventory = null;
  }
  const supported = !!(runnerInventory && runnerInventory.supported);
  setLinuxOnlyVisible(supported);
  if (!supported) return;
  const list = document.getElementById("runner-list");
  const status = document.getElementById("runner-inventory-status");
  const runners = runnerInventory.runners || [];
  const labels = { steam: "Steam", custom: "Custom", heroic: "Heroic", lutris: "Lutris", system: "System" };
  status.textContent = runners.length + " compatibility tool" + (runners.length === 1 ? "" : "s") +
    " detected. umu-launcher: " + (runnerInventory.umu_available ? "available" : "not found") +
    ". GE-Proton installs to " + runnerInventory.install_dir + ".";
  list.innerHTML = runners.length
    ? runners.map((r) => "<li><span>" + escapeHtml(r.name) + ' <span class="runner-meta">' +
        escapeHtml(labels[r.source] || r.source) + " · " + escapeHtml(r.kind) + "</span></span>" +
        (r.removable ? '<button type="button" class="btn-danger" data-remove-runner="' + escapeHtml(r.id) + '">Remove</button>' : "") +
        "</li>").join("")
    : "<li><span>No Proton or Wine builds detected.</span></li>";
  const sel = document.getElementById("set-proton-default");
  if (sel) {
    sel.innerHTML = '<option value="">Automatic (GE-Proton preferred)</option>' + runnerOptionsHtml("");
    sel.value = settings.protonDefault || "";
  }
  refreshSharedShaderCaches();
}

async function refreshSharedShaderCaches() {
  const el = document.getElementById("runner-shared-cache");
  if (!invoke || !el) return;
  try {
    const report = await invoke("shared_shader_caches");
    el.textContent = report.entries.length
      ? report.entries.map((e) => e.label + ": " + formatBytes(e.bytes)).join(" · ")
      : "No shared shader caches found.";
  } catch (e) {
    el.textContent = String(e);
  }
}

async function refreshGameShaderCache(id) {
  const row = document.getElementById("settings-shader-row");
  const el = document.getElementById("settings-shader-status");
  if (!row || !el) return;
  if (!invoke || !runnerInventory || !runnerInventory.supported) {
    row.hidden = true;
    return;
  }
  row.hidden = false;
  el.textContent = "Checking shader caches…";
  try {
    const report = await invoke("game_shader_cache", { id });
    el.textContent = report.entries.length
      ? formatBytes(report.total_bytes) + " total · " + report.entries.map((e) => e.label + ": " + formatBytes(e.bytes)).join(" · ")
      : "No shader cache for this game yet.";
  } catch (e) {
    el.textContent = String(e);
  }
}

async function reloadReleaseList() {
  const status = document.getElementById("runner-release-status");
  const list = document.getElementById("runner-releases");
  if (!invoke || !list) return;
  status.textContent = "Loading releases…";
  try {
    const releases = await invoke("ge_proton_releases");
    list.innerHTML = releases.map((r) => "<li><span>" + escapeHtml(r.tag) + ' <span class="runner-meta">' +
      (r.size ? formatBytes(r.size) : "") + (r.checksum_url ? "" : " · no checksum") + "</span></span>" +
      (r.installed
        ? '<button type="button" class="btn-danger" data-remove-runner="' + escapeHtml(r.tag) + '">Remove</button>'
        : '<button type="button" class="btn-primary" data-install-runner="' + escapeHtml(r.tag) + '"' + (r.checksum_url ? "" : " disabled") + ">Install</button>") +
      "</li>").join("");
    status.textContent = releases.length + " release" + (releases.length === 1 ? "" : "s") + " found.";
  } catch (e) {
    status.textContent = String(e);
  }
}

async function handleRunnerClick(e) {
  const remove = e.target.closest("[data-remove-runner]");
  const install = e.target.closest("[data-install-runner]");
  if (!invoke || (!remove && !install)) return;
  const button = remove || install;
  button.disabled = true;
  try {
    if (remove) {
      toast(await invoke("remove_ge_proton", { name: remove.dataset.removeRunner }));
    } else {
      toast(await invoke("install_ge_proton_release", { tag: install.dataset.installRunner }));
    }
    if (document.getElementById("runner-releases").children.length) await reloadReleaseList();
    await refreshRunnerManager();
    await refreshSettingsDynamic();
  } catch (err) {
    toast(String(err));
    button.disabled = false;
  }
}

document.getElementById("runner-list")?.addEventListener("click", handleRunnerClick);
document.getElementById("runner-releases")?.addEventListener("click", handleRunnerClick);
document.getElementById("runner-refresh-releases")?.addEventListener("click", reloadReleaseList);

document.getElementById("runner-clear-shared")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    await invoke("clear_shared_shader_caches");
    toast("Shared shader caches cleared.");
    refreshSharedShaderCaches();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("settings-shader-clear")?.addEventListener("click", async () => {
  if (!invoke || !currentSettingsGame) return;
  try {
    await invoke("clear_game_shader_cache", { id: currentSettingsGame.id });
    toast("Shader cache cleared.");
    refreshGameShaderCache(currentSettingsGame.id);
  } catch (e) {
    toast(String(e));
  }
});

if (listen) {
  listen("ge-proton-progress", (event) => {
    const p = event.payload || {};
    const bar = document.getElementById("runner-progress");
    const status = document.getElementById("runner-release-status");
    if (!bar || !status) return;
    bar.hidden = p.stage === "done";
    const pct = p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
    bar.value = p.stage === "downloading" ? pct : 100;
    status.textContent = p.stage === "downloading"
      ? p.tag + ": downloading " + pct + "% (" + formatBytes(p.downloaded) + (p.total ? " / " + formatBytes(p.total) : "") + ")"
      : p.tag + ": " + p.stage + "…";
  });
}

setTimeout(() => { refreshRunnerManager(); }, 2500);

// ---- Launch log viewer ----------------------------------------------

let launchLogGameId = null;
let launchLogSessions = [];
let launchLogIndex = 0;
let launchLogReturnFocus = null;

function launchLogModal() {
  return document.getElementById("launch-log-modal");
}

function renderLaunchLog(view) {
  const body = document.getElementById("launch-log-body");
  const meta = document.getElementById("launch-log-meta");
  const label = document.getElementById("launch-log-session");
  launchLogSessions = view?.sessions || [];
  const current = view?.session || null;
  launchLogIndex = current ? Math.max(0, launchLogSessions.findIndex((s) => s.session === current.session)) : 0;
  body.textContent = "";
  if (!view || !current || !view.lines.length) {
    const empty = document.createElement("span");
    empty.className = "launch-log-empty";
    empty.textContent = invoke
      ? "No launch log recorded for this game yet. Launch the game once and its output will appear here."
      : "Launch logs are available in the installed app.";
    body.appendChild(empty);
    label.textContent = "";
    meta.textContent = "";
  } else {
    for (const line of view.lines) {
      const span = document.createElement("span");
      span.className = line.error ? "launch-log-line error" : "launch-log-line";
      span.textContent = line.text + "\n";
      body.appendChild(span);
    }
    const started = current.started_unix_ms ? new Date(current.started_unix_ms).toLocaleString() : "";
    label.textContent = `Session ${launchLogSessions.length - launchLogIndex} of ${launchLogSessions.length}`;
    const size = current.size_bytes >= 1024 ? `${Math.round(current.size_bytes / 1024)} KB` : `${current.size_bytes} B`;
    meta.textContent = `${started} · ${current.status} · ${size}${view.truncated ? " · earlier output dropped" : ""}`;
    // Jump to the end, where launch failures usually show up.
    body.scrollTop = body.scrollHeight;
  }
  const prev = document.getElementById("launch-log-prev");
  const next = document.getElementById("launch-log-next");
  if (prev) prev.disabled = launchLogIndex >= launchLogSessions.length - 1;
  if (next) next.disabled = launchLogIndex <= 0;
}

async function loadLaunchLog(session = null) {
  if (!launchLogGameId) return;
  if (!invoke) {
    renderLaunchLog(null);
    return;
  }
  try {
    const view = await invoke("read_launch_log", { id: launchLogGameId, session });
    renderLaunchLog(view);
  } catch (e) {
    renderLaunchLog(null);
    toast(`Could not read launch log: ${e}`, true);
  }
}

async function openLaunchLog(gameId, title = "") {
  if (!gameId) return;
  launchLogGameId = gameId;
  launchLogReturnFocus = document.activeElement;
  const modal = launchLogModal();
  if (!modal) return;
  document.getElementById("launch-log-title").textContent = title ? `Launch log · ${title}` : "Launch log";
  modal.hidden = false;
  await loadLaunchLog(null);
  focusFirstControl(modal);
}

function closeLaunchLog() {
  const modal = launchLogModal();
  if (modal) modal.hidden = true;
  const target = launchLogReturnFocus;
  launchLogReturnFocus = null;
  if (target && typeof target.focus === "function" && document.contains(target)) target.focus();
}

function moveLaunchLogSession(delta) {
  // Sessions are newest first: delta -1 = older, +1 = newer.
  const target = launchLogIndex - delta;
  if (target < 0 || target >= launchLogSessions.length) return;
  loadLaunchLog(launchLogSessions[target].session);
}

function scrollLaunchLog(direction) {
  const body = document.getElementById("launch-log-body");
  if (body) body.scrollBy({ top: direction * Math.max(60, body.clientHeight * 0.8), behavior: "smooth" });
}

function handleLaunchLogKey(e) {
  if (e.key === "ArrowUp" || e.key === "PageUp") { e.preventDefault(); scrollLaunchLog(-1); }
  else if (e.key === "ArrowDown" || e.key === "PageDown") { e.preventDefault(); scrollLaunchLog(1); }
  else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    e.preventDefault();
    movePanelFocus(e.key);
  }
}

document.getElementById("gd-launch-log")?.addEventListener("click", () => {
  if (currentDetailGame) openLaunchLog(currentDetailGame.id, currentDetailGame.title);
});
document.getElementById("launch-log-close")?.addEventListener("click", closeLaunchLog);
document.getElementById("launch-log-prev")?.addEventListener("click", () => moveLaunchLogSession(-1));
document.getElementById("launch-log-next")?.addEventListener("click", () => moveLaunchLogSession(1));
document.getElementById("launch-log-refresh")?.addEventListener("click", () => {
  const s = launchLogSessions[launchLogIndex];
  loadLaunchLog(s ? s.session : null);
});
document.getElementById("launch-log-copy")?.addEventListener("click", async () => {
  const body = document.getElementById("launch-log-body");
  const text = body ? body.textContent : "";
  try {
    await navigator.clipboard.writeText(text);
    toast("Launch log copied to clipboard.");
  } catch {
    // Fallback for webviews without async clipboard access.
    const area = document.createElement("textarea");
    area.value = text;
    document.body.appendChild(area);
    area.select();
    let ok = false;
    try { ok = document.execCommand("copy"); } catch { ok = false; }
    area.remove();
    toast(ok ? "Launch log copied to clipboard." : "Could not copy the launch log.", !ok);
  }
});
document.getElementById("launch-log-clear")?.addEventListener("click", async () => {
  if (!launchLogGameId || !invoke) return;
  try {
    toast(await invoke("clear_launch_logs", { id: launchLogGameId }));
    await loadLaunchLog(null);
  } catch (e) {
    toast(`Could not clear launch logs: ${e}`, true);
  }
});


// ---- Handheld Layout, Top Bar Status, Quick Menu Controls, OSK & Touch ----

let lastOverlayComboTriggered = false;
let guideHoldStartAt = 0;
let quickVolMuted = false;

function isHandheldViewport() {
  const w = window.innerWidth || 1920;
  const h = window.innerHeight || 1080;
  const dpr = window.devicePixelRatio || 1;
  if (w <= 1366 && h <= 860 && w >= 800) return true;
  if (dpr >= 1.4 && w <= 1400 && h <= 900) return true;
  return false;
}

function applyHandheldLayout() {
  const pref = settings.handheldScale || "auto";
  let enable = false;
  let scale = "standard";
  if (pref === "off") {
    enable = false;
  } else if (pref === "standard") {
    enable = true;
    scale = "standard";
  } else if (pref === "large") {
    enable = true;
    scale = "large";
  } else {
    enable = !!(detectedHandheldProfile?.is_handheld || isHandheldViewport());
    scale = "standard";
  }
  document.body.classList.toggle("handheld-ui", enable);
  if (enable) document.body.dataset.handheldScale = scale;
  else delete document.body.dataset.handheldScale;
}

function adjustFocusedRange(dir) {
  const el = document.activeElement;
  if (!el || el.tagName !== "INPUT" || el.type !== "range") return false;
  const step = Number(el.step) || 5;
  const min = Number(el.min) || 0;
  const max = Number(el.max) || 100;
  const next = Math.max(min, Math.min(max, Number(el.value) + dir * step));
  el.value = String(next);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

function checkHandheldOverlayCombo(pad) {
  const combo = settings.overlayCombo || "view_plus_menu";
  if (combo === "disabled") return;
  const b = (i) => !!pad.buttons[i]?.pressed;
  let active = false;
  if (combo === "view_plus_menu") {
    active = b(8) && b(9);
  } else if (combo === "lb_rb_menu") {
    active = b(4) && b(5) && b(9);
  } else if (combo === "guide_long_press") {
    if (b(16)) {
      if (!guideHoldStartAt) guideHoldStartAt = performance.now();
      active = performance.now() - guideHoldStartAt >= 450;
    } else {
      guideHoldStartAt = 0;
    }
  }
  if (active && !lastOverlayComboTriggered) {
    lastOverlayComboTriggered = true;
    toggleHandheldQuickOverlay(true);
  } else if (!active) {
    lastOverlayComboTriggered = false;
  }
}

async function toggleHandheldQuickOverlay(fromGlobalCombo = false) {
  const drawer = document.getElementById("quick-panel");
  if (!drawer) return;
  const opening = drawer.hidden;
  if (opening && fromGlobalCombo && invoke) {
    invoke("handheld_bring_to_front").catch(() => {});
  }
  await openQuickPanel();
  if (opening) {
    refreshHandheldQuickControls().catch(() => {});
  }
}

function updateHeaderStatusUI(st) {
  const wifiEl = document.getElementById("hdr-wifi");
  const battWrap = document.getElementById("hdr-battery");
  const battTxt = document.getElementById("hdr-battery-text");
  const qClock = document.getElementById("quick-clock");
  const qWifi = document.getElementById("quick-wifi-pill");
  const qBatt = document.getElementById("quick-batt-pill");

  const nowStr = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (qClock) qClock.textContent = nowStr;

  const online = st ? !!st.wifi_connected : navigator.onLine !== false;
  if (wifiEl) {
    wifiEl.classList.toggle("online", online);
    wifiEl.classList.toggle("offline", !online);
    wifiEl.title = st?.wifi_ssid ? `Wi-Fi: ${st.wifi_ssid}` : online ? "Online" : "Offline";
  }
  if (qWifi) {
    qWifi.textContent = st?.wifi_ssid
      ? `Wi-Fi: ${st.wifi_ssid}`
      : online
        ? "Wi-Fi: Connected"
        : "Wi-Fi: Offline";
  }

  const pct = st?.battery_percent;
  const charging = !!st?.charging;
  if (typeof pct === "number" && battWrap && battTxt) {
    battWrap.hidden = false;
    battTxt.textContent = `${pct}%${charging ? " ⚡" : ""}`;
    battWrap.classList.toggle("low-batt", !charging && pct <= 20);
    battWrap.classList.toggle("charging", charging);
    if (qBatt) qBatt.textContent = `Battery: ${pct}%${charging ? " ⚡" : ""}`;
  } else if (qBatt) {
    qBatt.textContent = "Power: AC";
  }
}

async function refreshHandheldQuickControls() {
  const titleEl = document.getElementById("quick-running-title");
  const resumeBtn = document.getElementById("quick-resume-btn");
  const closeBtn = document.getElementById("quick-close-game-btn");
  const hasRunning = !!currentRunningGame;
  if (titleEl) titleEl.textContent = hasRunning ? currentRunningGame.title : "No game running";
  if (resumeBtn) resumeBtn.disabled = !hasRunning;
  if (closeBtn) closeBtn.disabled = !hasRunning;

  if (invoke) {
    try {
      const st = await invoke("handheld_quick_status");
      updateHeaderStatusUI(st);
      const volSlider = document.getElementById("quick-vol-slider");
      const volVal = document.getElementById("quick-vol-val");
      if (typeof st.volume_percent === "number" && volSlider && volVal) {
        volSlider.value = String(st.volume_percent);
        volVal.textContent = `${st.volume_percent}%`;
      }
      quickVolMuted = !!st.volume_muted;
      const muteBtn = document.getElementById("quick-vol-mute");
      if (muteBtn) muteBtn.textContent = quickVolMuted ? "Unmute" : "Mute";

      const brSlider = document.getElementById("quick-bright-slider");
      const brVal = document.getElementById("quick-bright-val");
      if (typeof st.brightness_percent === "number" && brSlider && brVal) {
        brSlider.value = String(st.brightness_percent);
        brVal.textContent = `${st.brightness_percent}%`;
      }
      if (brSlider) brSlider.disabled = !st.brightness_supported;

      document.querySelectorAll("#quick-power-modes .quick-seg-btn").forEach((btn) => {
        btn.classList.toggle("active", btn.dataset.mode === st.power_mode);
      });
      if (window.OmniPlayHandheldHw) window.OmniPlayHandheldHw.refresh();
    } catch { /* ignore on resume */ }
  } else {
    let pct = 86;
    let charging = true;
    if (navigator.getBattery) {
      try {
        const b = await navigator.getBattery();
        pct = Math.round((b.level || 0.86) * 100);
        charging = !!b.charging;
      } catch { /* ignore */ }
    }
    updateHeaderStatusUI({ wifi_connected: navigator.onLine !== false, battery_percent: pct, charging });
  }
}

// Wire Quick Menu controls
document.getElementById("quick-resume-btn")?.addEventListener("click", async () => {
  const drawer = document.getElementById("quick-panel");
  if (drawer) drawer.hidden = true;
  if (invoke) {
    try { await invoke("handheld_resume_game"); } catch { /* ignore */ }
  }
  toast(`Resuming ${currentRunningGame?.title || "game"}`);
});

document.getElementById("quick-close-game-btn")?.addEventListener("click", async () => {
  if (!invoke || !currentRunningGame) return;
  try {
    await invoke("stop_running_game");
    toast(`Closed ${currentRunningGame.title}`);
    currentRunningGame = null;
    refreshHandheldQuickControls();
  } catch (e) {
    toast(String(e));
  }
});

let quickScreenshotBusy = false;
document.getElementById("quick-shot-btn")?.addEventListener("click", async () => {
  if (!invoke) {
    toast("Screenshot saved (preview mode).");
    return;
  }
  if (quickScreenshotBusy) return;
  quickScreenshotBusy = true;
  try {
    const game = currentRunningGame;
    const { path, gallery_error: galleryError } = await invoke("handheld_take_screenshot");
    if (galleryError) {
      toast(`Screenshot saved: ${path}. It could not be added to the game gallery.`, true);
    } else if (game) {
      toast(`Screenshot saved to ${game.title}: ${path}`);
    } else {
      toast(`Screenshot saved: ${path}`);
    }
    if (currentDetailGame) loadGameScreenshots(currentDetailGame);
  } catch (e) {
    toast(String(e), true);
  } finally {
    quickScreenshotBusy = false;
  }
});

const quickVolSlider = document.getElementById("quick-vol-slider");
const quickVolVal = document.getElementById("quick-vol-val");
quickVolSlider?.addEventListener("input", () => {
  if (quickVolVal) quickVolVal.textContent = `${quickVolSlider.value}%`;
});
quickVolSlider?.addEventListener("change", async () => {
  const v = Number(quickVolSlider.value);
  if (invoke) {
    try { await invoke("handheld_set_volume", { percent: v, muted: false }); quickVolMuted = false; }
    catch (e) { toast(String(e)); }
  }
});
document.getElementById("quick-vol-mute")?.addEventListener("click", async () => {
  quickVolMuted = !quickVolMuted;
  const btn = document.getElementById("quick-vol-mute");
  if (btn) btn.textContent = quickVolMuted ? "Unmute" : "Mute";
  const v = Number(quickVolSlider?.value || 70);
  if (invoke) {
    try { await invoke("handheld_set_volume", { percent: v, muted: quickVolMuted }); }
    catch (e) { toast(String(e)); }
  }
});

const quickBrightSlider = document.getElementById("quick-bright-slider");
const quickBrightVal = document.getElementById("quick-bright-val");
quickBrightSlider?.addEventListener("input", () => {
  if (quickBrightVal) quickBrightVal.textContent = `${quickBrightSlider.value}%`;
});
quickBrightSlider?.addEventListener("change", async () => {
  const v = Number(quickBrightSlider.value);
  if (invoke) {
    try { await invoke("handheld_set_brightness", { percent: v }); }
    catch (e) { toast(String(e)); }
  }
});

document.querySelectorAll("#quick-power-modes .quick-seg-btn").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const mode = btn.dataset.mode;
    document.querySelectorAll("#quick-power-modes .quick-seg-btn").forEach((b) =>
      b.classList.toggle("active", b === btn)
    );
    if (invoke) {
      try {
        await invoke("handheld_set_power_mode", { mode });
        toast(`Power mode: ${mode}`);
      } catch (e) {
        toast(String(e));
      }
    } else {
      toast(`Power mode: ${mode}`);
    }
  });
});

// Wire Handheld settings controls
const setHhScale = document.getElementById("set-handheld-scale");
if (setHhScale) {
  setHhScale.value = settings.handheldScale || "auto";
  setHhScale.addEventListener("change", () => {
    settings.handheldScale = setHhScale.value;
    saveSettings();
    applyHandheldLayout();
  });
}
const setOverlayCombo = document.getElementById("set-overlay-combo");
if (setOverlayCombo) {
  setOverlayCombo.value = settings.overlayCombo || "view_plus_menu";
  setOverlayCombo.addEventListener("change", () => {
    settings.overlayCombo = setOverlayCombo.value;
    saveSettings();
  });
}
const setNavHaptics = document.getElementById("set-nav-haptics");
if (setNavHaptics) {
  setNavHaptics.checked = settings.navHaptics !== false;
  setNavHaptics.addEventListener("change", () => {
    settings.navHaptics = setNavHaptics.checked;
    saveSettings();
  });
}
const setOskEnabled = document.getElementById("set-osk-enabled");
if (setOskEnabled) {
  setOskEnabled.checked = settings.oskEnabled !== false;
  setOskEnabled.addEventListener("change", () => {
    settings.oskEnabled = setOskEnabled.checked;
    saveSettings();
    const trig = document.getElementById("search-osk-btn");
    if (trig) trig.hidden = !settings.oskEnabled;
  });
}

// Global keyboard shortcuts for Quick Menu: Ctrl+Shift+O or F12
window.addEventListener("keydown", (e) => {
  if ((e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "o") || e.key === "F12") {
    e.preventDefault();
    toggleHandheldQuickOverlay(false);
  }
});

// ---- Built-in Controller-Navigable On-Screen Keyboard (OSK) ---------

const OSK_ALPHA = [
  ["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
  ["A", "S", "D", "F", "G", "H", "J", "K", "L", "⌫"],
  ["Z", "X", "C", "V", "B", "N", "M", "-", "'", "Clear"],
  ["123", "Space", "Search"],
];
const OSK_SYMBOLS = [
  ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
  ["!", "@", "#", ":", ".", "/", "_", "+", "&", "⌫"],
  ["(", ")", "[", "]", "?", ",", ";", "=", "*", "Clear"],
  ["ABC", "Space", "Search"],
];
let oskSymbols = false;
let oskRow = 0;
let oskCol = 0;
let oskValue = "";

function renderOsk() {
  const grid = document.getElementById("osk-grid");
  const prev = document.getElementById("osk-preview");
  if (!grid || !prev) return;
  prev.value = oskValue;
  const rows = oskSymbols ? OSK_SYMBOLS : OSK_ALPHA;
  oskRow = Math.max(0, Math.min(oskRow, rows.length - 1));
  oskCol = Math.max(0, Math.min(oskCol, rows[oskRow].length - 1));
  grid.innerHTML = rows
    .map((row, r) => {
      const btns = row
        .map((key, c) => {
          const cls = [
            "osk-key",
            key === "Space" ? "space" : key.length > 2 ? "wide" : "",
            r === oskRow && c === oskCol ? "active" : "",
          ].filter(Boolean).join(" ");
          return `<button type="button" class="${cls}" data-r="${r}" data-c="${c}" data-k="${escapeHtml(key)}">${escapeHtml(key)}</button>`;
        })
        .join("");
      return `<div class="osk-row">${btns}</div>`;
    })
    .join("");
  grid.querySelectorAll(".osk-key").forEach((btn) => {
    btn.addEventListener("click", () => {
      oskRow = Number(btn.dataset.r);
      oskCol = Number(btn.dataset.c);
      handleOskKey(btn.dataset.k);
    });
  });
}

let oskTargetInput = null;

function openOsk(targetInput = null) {
  if (settings.oskEnabled === false) return;
  const modal = document.getElementById("osk-modal");
  if (!modal) return;
  oskTargetInput = targetInput instanceof HTMLInputElement ? targetInput : null;
  oskValue = oskTargetInput
    ? (oskTargetInput.value || "")
    : (searchText || document.getElementById("search")?.value || "");
  oskRow = 0;
  oskCol = 0;
  modal.hidden = false;
  renderOsk();
}

function closeOsk(applySearch) {
  const modal = document.getElementById("osk-modal");
  if (modal) modal.hidden = true;
  if (applySearch) {
    if (oskTargetInput) {
      oskTargetInput.value = oskValue;
      oskTargetInput.dispatchEvent(new Event("input", { bubbles: true }));
    } else {
      const searchEl = document.getElementById("search");
      if (searchEl) {
        searchEl.value = oskValue;
        searchText = oskValue;
        focusRow = 0;
        focusIndex = 0;
        render();
      }
    }
  }
  oskTargetInput = null;
}

function oskInsert(ch) {
  oskValue += ch;
  renderOsk();
}

function oskBackspace() {
  oskValue = oskValue.slice(0, -1);
  renderOsk();
}

function toggleOskSymbols() {
  oskSymbols = !oskSymbols;
  renderOsk();
}

function handleOskKey(key) {
  if (key === "⌫") oskBackspace();
  else if (key === "Clear") { oskValue = ""; renderOsk(); }
  else if (key === "Space") oskInsert(" ");
  else if (key === "123" || key === "ABC") toggleOskSymbols();
  else if (key === "Search") closeOsk(true);
  else oskInsert(key.toLowerCase());
}

function moveOskFocus(dx, dy) {
  const rows = oskSymbols ? OSK_SYMBOLS : OSK_ALPHA;
  oskRow = (oskRow + dy + rows.length) % rows.length;
  const cols = rows[oskRow].length;
  oskCol = (oskCol + dx + cols) % cols;
  renderOsk();
}

function pressOskActiveKey() {
  const rows = oskSymbols ? OSK_SYMBOLS : OSK_ALPHA;
  const key = rows[oskRow]?.[oskCol];
  if (key) handleOskKey(key);
}

document.getElementById("search-osk-btn")?.addEventListener("click", openOsk);
document.getElementById("osk-done")?.addEventListener("click", () => closeOsk(true));
document.getElementById("osk-close")?.addEventListener("click", () => closeOsk(false));

// ---- Touch & Swipe Gestures (Edge swipe to open/close Quick Menu) ---

let touchStartX = 0;
let touchStartY = 0;
window.addEventListener("touchstart", (e) => {
  const t = e.touches?.[0];
  if (!t) return;
  touchStartX = t.clientX;
  touchStartY = t.clientY;
}, { passive: true });

window.addEventListener("touchend", (e) => {
  const t = e.changedTouches?.[0];
  if (!t) return;
  const dx = t.clientX - touchStartX;
  const dy = Math.abs(t.clientY - touchStartY);
  if (dy > 60) return;
  const drawer = document.getElementById("quick-panel");
  if (!drawer) return;
  // Swipe left from right edge -> open Quick Menu
  if (drawer.hidden && touchStartX > window.innerWidth - 38 && dx < -55) {
    toggleHandheldQuickOverlay(false);
  } else if (!drawer.hidden && dx > 70) {
    // Swipe right -> dismiss Quick Menu
    drawer.hidden = true;
  }
}, { passive: true });

// Initialize Handheld Layout & Top Bar Status polling
window.addEventListener("resize", applyHandheldLayout);
applyHandheldLayout();
refreshHandheldQuickControls();
setInterval(() => {
  refreshHandheldQuickControls().catch(() => {});
}, 30000);
