/*
 * E2E mock for the Tauri IPC bridge (scripts/native-bridge.js).
 *
 * Loaded before the app bundles so uni.request (XMLHttpRequest) goes through
 * a deterministic mock OpenWrt router instead of a real device.
 */
(function () {
  var calls = [];
  var openUrls = [];

  var MAC1 = 'aa:bb:cc:dd:ee:01';
  var MAC2 = 'aa:bb:cc:dd:ee:02';

  function toBase64(str) {
    var bytes = new TextEncoder().encode(str);
    var binary = '';
    for (var i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
    return btoa(binary);
  }

  function response(payload) {
    return {
      status: 200,
      statusText: 'OK',
      headers: 'Content-Type: application/json\r\n',
      body: toBase64(JSON.stringify(payload))
    };
  }

  function netDev(name, devtype, speed, carrier) {
    return {
      name: name,
      devtype: devtype,
      up: true,
      mac: '52:54:00:12:34:' + (name.length % 10) + '1',
      macaddr: '52:54:00:12:34:' + (name.length % 10) + '1',
      link: { carrier: carrier !== false, speed: speed || 1000, duplex: 'full' },
      stats: {
        rx_bytes: 123456789,
        tx_bytes: 9876543,
        rx_packets: 123456,
        tx_packets: 23456,
        rx_errors: 0,
        tx_errors: 0
      }
    };
  }

  var NET_DEVICES = {
    'br-lan': netDev('br-lan', 'bridge', 1000, true),
    eth1: netDev('eth1', 'ethernet', 1000, true),
    lan1: netDev('lan1', 'ethernet', 1000, true),
    lan2: netDev('lan2', 'ethernet', 1000, false),
    wlan0: netDev('wlan0', 'wireless', 866, true)
  };

  var INTERFACES = [
    {
      interface: 'wan',
      up: true,
      proto: 'dhcp',
      uptime: 86400,
      l3_device: 'eth1',
      device: 'eth1',
      'ipv4-address': [{ address: '203.0.113.42', mask: 24 }],
      'ipv6-address': [{ address: '2409:8a55:1:2::42', mask: 64 }],
      route: [{ target: '0.0.0.0', mask: 0, nexthop: '203.0.113.1' }],
      'dns-server': ['1.1.1.1', '8.8.8.8']
    },
    {
      interface: 'lan',
      up: true,
      proto: 'static',
      uptime: 86400,
      l3_device: 'br-lan',
      device: 'br-lan',
      'ipv4-address': [{ address: '192.168.1.1', mask: 24 }],
      'ipv6-address': [{ address: 'fd00:1234::1', mask: 64 }],
      'ipv6-prefix-assignment': [{ address: 'fd00:1234::', mask: 64 }]
    },
    {
      interface: 'loopback',
      up: true,
      proto: 'static',
      uptime: 86400,
      l3_device: 'lo',
      device: 'lo',
      'ipv4-address': [{ address: '127.0.0.1', mask: 8 }]
    }
  ];

  var RADIOS = {
    radio0: {
      config: { band: '2g', channel: 6 },
      iwinfo: {
        hardware: { name: 'MediaTek MT7981' },
        hwmodes_text: '802.11ax',
        channel: 6,
        encryption: {}
      },
      interfaces: [
        {
          ifname: 'phy0-ap0',
          config: { mode: 'ap' },
          iwinfo: {
            ssid: 'HomeWiFi',
            bssid: '52:54:00:aa:bb:01',
            mode: 'Master',
            signal: -48,
            noise: -95,
            bitrate: 866000,
            encryption: { enabled: true, wpa: [2], authentication: ['psk2'], ciphers: ['ccmp'] }
          }
        }
      ]
    },
    radio1: {
      config: { band: '5g', channel: 36 },
      iwinfo: {
        hardware: { name: 'MediaTek MT7981' },
        hwmodes_text: '802.11ax',
        channel: 36,
        encryption: {}
      },
      interfaces: [
        {
          ifname: 'phy1-ap0',
          config: { mode: 'ap' },
          iwinfo: {
            ssid: 'HomeWiFi-5G',
            bssid: '52:54:00:aa:bb:02',
            mode: 'Master',
            signal: -55,
            noise: -96,
            bitrate: 1201000,
            encryption: { enabled: true, wpa: [3], authentication: ['sae'], ciphers: ['ccmp'] }
          }
        }
      ]
    }
  };

  var WIRELESS_CLIENTS = [
    {
      mac: MAC1,
      signal: -52,
      noise: -95,
      connected_time: 3600,
      rx: { rate: 866000, mhz: 80, mcs: 9, vht: true },
      tx: { rate: 433000, mhz: 80, mcs: 9, vht: true }
    }
  ];

  var DHCP_LEASES = {
    dhcp_leases: [
      {
        macaddr: MAC1,
        hostname: 'iPhone',
        ipaddr: '192.168.1.100',
        expires: 3600,
        active: true
      },
      {
        macaddr: MAC2,
        hostname: 'Living-Room-TV',
        ipaddr: '192.168.1.101',
        expires: 7200,
        active: true
      }
    ],
    dhcp6_leases: [
      {
        macaddr: MAC1,
        hostname: 'iPhone',
        ip6addr: 'fd00:1234::100',
        expires: 3600,
        active: true
      }
    ]
  };

  var USERS = [
    {
      mac: MAC1,
      ip: '192.168.1.100',
      hostname: 'iPhone',
      nickname: 'Alice',
      online: 2,
      up_speed: 1200,
      down_speed: 2500,
      today_am_active_time: 70,
      today_pm_active_time: 40,
      today_up_flow: 1024 * 1024,
      today_down_flow: 4 * 1024 * 1024,
      app: 'YouTube',
      applist: [
        { name: 'YouTube', id: 1 },
        { name: 'GitHub', id: 2 },
        { name: 'Maps', id: 3 }
      ],
      url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ'
    },
    {
      mac: MAC2,
      ip: '192.168.1.101',
      hostname: 'Living-Room-TV',
      online: 0,
      up_speed: 0,
      down_speed: 0,
      today_am_active_time: 15,
      today_pm_active_time: 0,
      app: 'Netflix',
      applist: [{ name: 'Netflix', id: 4 }]
    }
  ];

  function realtimeStats(args) {
    var base = 1750000000;
    if (args && args.mode === 'load') {
      return {
        result: [
          [base + 0, 120, 100, 90],
          [base + 2, 130, 105, 92],
          [base + 4, 150, 112, 95],
          [base + 6, 140, 110, 96],
          [base + 8, 160, 115, 98],
          [base + 10, 155, 118, 100]
        ]
      };
    }
    var rxStep = args && args.device === 'eth1' ? 2 * 1024 * 1024 : 300 * 1024;
    var txStep = args && args.device === 'eth1' ? 512 * 1024 : 100 * 1024;
    var points = [];
    for (var i = 0; i < 6; i++) {
      points.push([base + i * 2, 1000000 + i * rxStep, 0, 200000 + i * txStep, 0]);
    }
    return { result: points };
  }

  function callResult(object, method, args) {
    var key = object + '.' + method;

    if (object === 'session' && method === 'login') {
      return [0, { ubus_rpc_session: 'mock-session' }];
    }

    switch (key) {
      case 'system.board':
        return [
          0,
          {
            model: 'OpenWrt One',
            hostname: 'OpenWrt',
            system: 'aarch64',
            kernel: '6.6.73',
            release: {
              distribution: 'OpenWrt',
              version: '24.10.0',
              target: 'mediatek/filogic'
            }
          }
        ];
      case 'system.info':
        return [
          0,
          {
            memory: { total: 1073741824, available: 536870912, cached: 134217728 },
            load: [32768, 16384, 8192],
            localtime: 1750000000,
            uptime: 93784
          }
        ];
      case 'luci.getCPUUsage':
        return [0, { cpuusage: '23%' }];
      case 'luci.getOnlineUsers':
        return [0, { onlineusers: '5' }];
      case 'luci.getTempInfo':
        return [0, { tempinfo: '48°C' }];
      case 'luci.getMountPoints':
        return [
          0,
          {
            result: [
              { device: '/dev/root', mount: '/', size: 100000000, free: 50000000 },
              { device: '/dev/sda1', mount: '/overlay', size: 500000000, free: 450000000 },
              { device: 'tmpfs', mount: '/tmp', size: 134217728, free: 100000000 }
            ]
          }
        ];
      case 'luci.getRealtimeStats':
        return [0, realtimeStats(args || {})];
      case 'file.read':
        return [0, { data: args && args.path === '/proc/sys/net/netfilter/nf_conntrack_max' ? '16384' : '128' }];
      case 'network.interface.dump':
        return [0, { interface: INTERFACES }];
      case 'network.device.status':
        return [
          0,
          {
            device: Object.values(NET_DEVICES).map((d) => ({
              name: d.name,
              up: d.up,
              macaddr: d.macaddr,
              speed: d.link.speed,
              mtu: 1500,
              rx_bytes: d.stats.rx_bytes,
              rx_packets: d.stats.rx_packets,
              tx_bytes: d.stats.tx_bytes,
              tx_packets: d.stats.tx_packets
            }))
          }
        ];
      case 'luci-rpc.getNetworkDevices':
        return [0, NET_DEVICES];
      case 'luci-rpc.getBoardJSON':
        return [
          0,
          {
            network: {
              wan: { device: 'eth1' },
              lan: { ports: ['lan1', 'lan2'] }
            }
          }
        ];
      case 'luci-rpc.getWirelessDevices':
        return [0, RADIOS];
      case 'luci-rpc.getDHCPLeases':
        return [0, DHCP_LEASES];
      case 'iwinfo.assoclist':
        return [0, { results: WIRELESS_CLIENTS }];
      case 'appfilter.get_oaf_status':
        return [0, { data: { version: '6.2.0' } }];
      case 'appfilter.get_all_users':
        return [0, { data: { list: USERS } }];
      case 'appfilter.dev_visit_time':
        return [0, { list: [{ name: 'YouTube', t: 120 }, { name: 'GitHub', t: 45 }] }];
      case 'appfilter.dev_visit_list':
        return [0, { list: [{ tt: 1, ft: 1750000000, app: 'YouTube', url: 'https://youtube.com' }] }];
      case 'fwx.common':
        // Make the app take the standard OpenWrt entry path.
        return [2, 'Method not found'];
      default:
        return [2, 'Method not found'];
    }
  }

  function rpcResponse(req) {
    var params = req && req.params ? req.params : [];
    var object = params[1];
    var method = params[2];
    var args = params[3] || {};
    return {
      jsonrpc: '2.0',
      id: req && req.id !== undefined ? req.id : 1,
      result: callResult(object, method, args)
    };
  }

  function handleHttp(args) {
    var url = String(args && args.url || '');
    if (url.indexOf('/ubus') !== -1) {
      var body = null;
      try {
        body = args.body ? JSON.parse(args.body) : null;
      } catch (e) {
        body = null;
      }

      if (Array.isArray(body)) {
        return response(body.map(rpcResponse));
      }
      if (body && body.method === 'call') {
        return response(rpcResponse(body));
      }
      if (body && Array.isArray(body.params)) {
        // Some code paths send a single JSON-RPC object without "method".
        return response(rpcResponse(body));
      }
      return response([]);
    }

    if (url.indexOf('/cgi-bin/luci') !== -1) {
      return response({});
    }
    return response({});
  }

  async function invoke(command, args) {
    calls.push({ command: command, args: args });
    if (command === 'open_url') {
      openUrls.push(args && args.url);
      return null;
    }
    if (command === 'http_request') {
      return handleHttp(args || {});
    }
    throw new Error('Unsupported mock Tauri command: ' + command);
  }

  window.__E2E__ = { calls: calls, openUrls: openUrls };
  window.__TAURI_INTERNALS__ = { invoke: invoke };
  window.__TAURI__ = { core: { invoke: invoke } };
})();
